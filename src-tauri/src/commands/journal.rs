use crate::{common, error::{AppError, Result}, money};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input { from: String, to: String, kinds: Option<Vec<String>>, user_id: Option<i64>, search: Option<String> }

/// Lower case without accents, so "Beton" finds "béton".
fn plain(text: &str) -> String { super::catalog::folded(&text.to_lowercase()) }

/// Everything a sale can be looked up by: its numbers (and those of the invoice or credit note made from it), date,
/// customer, seller, note, articles and amounts.
fn searchable(connection: &Connection, id: i64, decimals: u32) -> Result<String> {
    let texts = common::rows(connection,
        "SELECT concat_ws(' ',d.number,d.date,strftime('%d/%m/%Y',d.date),d.note,c.name,c.phone,c.email,c.address,c.nif,c.nis,c.rc,c.ai,u.display_name,u.username,
            (SELECT group_concat(concat_ws(' ',o.number,o.note),' ') FROM documents o WHERE o.id=d.source_document_id OR o.source_document_id=d.id),
            (SELECT group_concat(concat_ws(' ',l.sku,l.name,l.detail,(SELECT group_concat(barcode,' ') FROM product_barcodes b WHERE b.product_id=l.product_id)),' ') FROM document_lines l WHERE l.document_id=d.id)) AS text
         FROM documents d LEFT JOIN customers c ON c.id=d.customer_id LEFT JOIN users u ON u.id=d.user_id WHERE d.id=?", [id])?;
    let mut text = texts.first().and_then(|row| row["text"].as_str()).unwrap_or_default().to_string();
    let amounts = common::rows(connection, "SELECT total_ttc AS amount FROM documents WHERE id=?1 UNION ALL SELECT unit_price FROM document_lines WHERE document_id=?1 UNION ALL SELECT total_ttc FROM document_lines WHERE document_id=?1", [id])?;
    let scale = 10_i64.pow(decimals);
    for row in amounts {
        let amount = row["amount"].as_i64().ok_or_else(AppError::internal)?;
        text.push_str(&if decimals == 0 { format!(" {amount}") } else { format!(" {}.{:0width$}", amount / scale, amount % scale, width = decimals as usize) });
    }
    Ok(plain(&text))
}

fn journal(connection: &Connection, input: Input) -> Result<Value> {
    common::period(&Some(input.from.clone()), &Some(input.to.clone()))?;
    if let Some(kinds) = &input.kinds {
        for kind in kinds { if !["ticket", "delivery", "invoice", "credit"].contains(&kind.as_str()) { return Err(AppError::invalid("errors.invalidKind")); } }
    }
    // Every word must be found, in any order. A search looks through all dates.
    let search = input.search.as_deref().unwrap_or_default().trim();
    if search.len() > 200 { return Err(AppError::invalid("errors.invalid")); }
    let words: Vec<String> = search.split_whitespace().map(|word| {
        if word.chars().all(|letter| letter.is_ascii_digit() || letter == ',' || letter == '.') { word.replace(',', ".") } else { plain(word) }
    }).collect();
    let searching = !words.is_empty();
    let decimals: u32 = connection.query_row("SELECT value FROM settings WHERE key='currency.decimals'", [], |row| row.get::<_, String>(0))?.parse().unwrap_or(2).min(6);
    let rows = common::rows(connection,
        "SELECT d.id,d.kind,d.number,d.date,d.customer_id AS customerId,c.name AS customerName,d.user_id AS userId,u.display_name AS userName,d.total_ht AS totalHt,d.total_tax AS totalTax,d.total_ttc AS totalTtc FROM documents d LEFT JOIN customers c ON c.id=d.customer_id LEFT JOIN users u ON u.id=d.user_id WHERE d.status='validated' AND d.kind IN ('ticket','delivery','invoice','credit') AND (?4 OR (d.date>=?1 AND d.date<=?2)) AND (?3 IS NULL OR d.user_id=?3) AND NOT(d.kind='invoice' AND d.source_document_id IS NOT NULL) ORDER BY d.date,d.id",
        params![input.from, input.to, input.user_id, searching])?;
    let mut selected = Vec::new();
    let mut ht = 0; let mut tax = 0; let mut ttc = 0;
    let mut sales = 0; let mut refunds = 0;
    let mut by_kind = BTreeMap::<String, i64>::new();
    for mut row in rows {
        let kind = row["kind"].as_str().ok_or_else(AppError::internal)?.to_string();
        if input.kinds.as_ref().is_some_and(|kinds| !kinds.contains(&kind)) { continue; }
        if searching {
            let text = searchable(connection, row["id"].as_i64().ok_or_else(AppError::internal)?, decimals)?;
            if !words.iter().all(|word| text.contains(word.as_str())) { continue; }
        }
        let sign = if kind == "credit" { -1 } else { 1 };
        let row_ht = row["totalHt"].as_i64().ok_or_else(AppError::internal)?;
        let row_tax = row["totalTax"].as_i64().ok_or_else(AppError::internal)?;
        let row_ttc = row["totalTtc"].as_i64().ok_or_else(AppError::internal)?;
        ht = money::add(ht, sign * row_ht)?;
        tax = money::add(tax, sign * row_tax)?;
        ttc = money::add(ttc, sign * row_ttc)?;
        if sign < 0 { refunds = money::add(refunds, row_ttc)?; } else { sales = money::add(sales, row_ttc)?; }
        by_kind.insert(kind.clone(), money::add(*by_kind.get(&kind).unwrap_or(&0), row_ttc)?);
        row["paid"] = json!(super::documents::paid(connection, row["id"].as_i64().ok_or_else(AppError::internal)?)?);
        selected.push(row);
    }
    // Money received belongs to a period, not to the sales a search found.
    let payments = if searching { Vec::new() } else { common::rows(connection, "SELECT method,COALESCE(SUM(amount),0) AS amount FROM payments WHERE substr(created_at,1,10)>=?1 AND substr(created_at,1,10)<=?2 GROUP BY method ORDER BY method", params![input.from, input.to])? };
    Ok(json!({ "summary": { "count": selected.len(), "totalHt": ht, "totalTax": tax, "totalTtc": ttc, "sales": sales, "refunds": refunds, "byKind": by_kind, "payments": payments }, "rows": selected }))
}

pub fn handle(connection: &Connection, command: &str, payload: &Value) -> Result<Value> {
    match command {
        "sales_journal" => journal(connection, common::decode(payload)?),
        "daily_summary" => {
            #[derive(Deserialize)] struct Day { date: String }
            let input: Day = common::decode(payload)?;
            common::date(&input.date)?;
            let journal = journal(connection, Input { from: input.date.clone(), to: input.date.clone(), kinds: None, user_id: None, search: None })?;
            let mut summary = journal["summary"].clone();
            summary["date"] = json!(input.date);
            summary["payments"] = json!(common::rows(connection, "SELECT method,COALESCE(SUM(amount),0) AS amount FROM payments WHERE substr(created_at,1,10)=? GROUP BY method ORDER BY method", [input.date])?);
            Ok(summary)
        }
        _ => Err(AppError::denied("errors.unknownCommand")),
    }
}