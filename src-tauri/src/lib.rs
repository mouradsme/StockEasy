pub mod error;
pub mod money;
mod commands;
mod common;
mod db;
mod dispatch;
pub mod models;
mod numbering;
pub mod permissions;
pub mod state;
#[cfg(feature = "desktop")]
mod printing;

#[cfg(test)]
mod test_support;

#[cfg(feature = "desktop")]
#[tauri::command]
async fn execute(state: tauri::State<'_, std::sync::Arc<state::State>>, command: String, payload: serde_json::Value) -> error::Result<serde_json::Value> {
	let state = state.inner().clone();
	tauri::async_runtime::spawn_blocking(move || state.execute(&command, payload)).await.map_err(|_| error::AppError::internal())?
}

#[cfg(feature = "desktop")]
pub fn run() {
	use tauri::Manager;
	tauri::Builder::default()
		.setup(|app| {
			let directory = app.path().app_data_dir()?;
			std::fs::create_dir_all(&directory)?;
			let state = state::State::open(&directory.join("stockeasy.sqlite3"))?;
			app.manage(std::sync::Arc::new(state));
			Ok(())
		})
		.invoke_handler(tauri::generate_handler![execute, printing::list_printers, printing::print_silent])
		.run(tauri::generate_context!())
		.expect("errors.desktopStartup");
}