const englishUnits = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen'];
const englishTens = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];
const frenchUnits = ['zéro', 'un', 'deux', 'trois', 'quatre', 'cinq', 'six', 'sept', 'huit', 'neuf', 'dix', 'onze', 'douze', 'treize', 'quatorze', 'quinze', 'seize'];
const frenchTens = ['', '', 'vingt', 'trente', 'quarante', 'cinquante', 'soixante'];
const arabicUnits = ['صفر', 'واحد', 'اثنان', 'ثلاثة', 'أربعة', 'خمسة', 'ستة', 'سبعة', 'ثمانية', 'تسعة', 'عشرة', 'أحد عشر', 'اثنا عشر', 'ثلاثة عشر', 'أربعة عشر', 'خمسة عشر', 'ستة عشر', 'سبعة عشر', 'ثمانية عشر', 'تسعة عشر'];
const arabicTens = ['', '', 'عشرون', 'ثلاثون', 'أربعون', 'خمسون', 'ستون', 'سبعون', 'ثمانون', 'تسعون'];
const arabicHundreds = ['', 'مائة', 'مائتان', 'ثلاثمائة', 'أربعمائة', 'خمسمائة', 'ستمائة', 'سبعمائة', 'ثمانمائة', 'تسعمائة'];

function englishChunk(value: number): string {
  if (value < 20) return englishUnits[value];
  if (value < 100) return englishTens[Math.floor(value / 10)] + (value % 10 ? `-${englishUnits[value % 10]}` : '');
  return `${englishUnits[Math.floor(value / 100)]} hundred` + (value % 100 ? ` ${englishChunk(value % 100)}` : '');
}

function frenchChunk(value: number, terminal = true): string {
  if (value < 17) return frenchUnits[value];
  if (value < 20) return `dix-${frenchUnits[value - 10]}`;
  if (value < 70) {
    const tens = frenchTens[Math.floor(value / 10)];
    const units = value % 10;
    return tens + (units === 1 ? ' et un' : units ? `-${frenchUnits[units]}` : '');
  }
  if (value < 80) return value === 71 ? 'soixante et onze' : `soixante-${frenchChunk(value - 60)}`;
  if (value < 100) return value === 80 ? `quatre-vingt${terminal ? 's' : ''}` : `quatre-vingt-${frenchChunk(value - 80)}`;
  const hundreds = Math.floor(value / 100);
  const remainder = value % 100;
  return (hundreds === 1 ? 'cent' : `${frenchUnits[hundreds]} cent${!remainder && terminal ? 's' : ''}`) + (remainder ? ` ${frenchChunk(remainder, terminal)}` : '');
}

function arabicChunk(value: number, construct = false): string {
  if (value < 20) return arabicUnits[value];
  if (value < 100) return (value % 10 ? `${arabicUnits[value % 10]} و` : '') + arabicTens[Math.floor(value / 10)];
  const hundreds = Math.floor(value / 100);
  const remainder = value % 100;
  const head = value === 200 && construct ? 'مائتا' : arabicHundreds[hundreds];
  return head + (remainder ? ` و${arabicChunk(remainder)}` : '');
}

function unsignedWords(value: bigint, language: string): string {
  if (value === 0n) return language === 'en' ? 'zero' : language === 'ar' ? 'صفر' : 'zéro';
  const englishScales = ['', 'thousand', 'million', 'billion', 'trillion', 'quadrillion'];
  const frenchScales = ['', 'mille', 'million', 'milliard', 'billion', 'billiard'];
  const arabicScales = [
    ['', '', '', ''], ['ألف', 'ألفان', 'آلاف', 'ألفًا'], ['مليون', 'مليونان', 'ملايين', 'مليونًا'],
    ['مليار', 'ملياران', 'مليارات', 'مليارًا'], ['تريليون', 'تريليونان', 'تريليونات', 'تريليونًا'],
    ['كوادريليون', 'كوادريليونان', 'كوادريليونات', 'كوادريليونًا'],
  ];
  const parts: string[] = [];
  let scale = 0;
  let remaining = value;
  while (remaining > 0n) {
    const chunk = Number(remaining % 1000n);
    if (chunk) {
      if (language === 'en') parts.unshift(englishChunk(chunk) + (scale ? ` ${englishScales[scale]}` : ''));
      else if (language === 'ar') {
        const [singular, dual, plural, accusative] = arabicScales[scale];
        parts.unshift(!scale ? arabicChunk(chunk) : chunk === 1 ? singular : chunk === 2 ? dual : `${arabicChunk(chunk, true)} ${chunk <= 10 ? plural : chunk % 100 === 0 ? singular : accusative}`);
      } else {
        parts.unshift(scale === 1 && chunk === 1 ? 'mille' : frenchChunk(chunk, scale !== 1) + (scale ? ` ${frenchScales[scale]}${scale > 1 && chunk > 1 ? 's' : ''}` : ''));
      }
    }
    remaining /= 1000n;
    scale++;
  }
  return parts.join(language === 'ar' ? ' و' : ' ');
}

export function numberToWords(value: number, language = 'fr'): string {
  if (!Number.isSafeInteger(value)) throw new RangeError('errors.overflow');
  const negative = value < 0 ? language === 'en' ? 'minus ' : language === 'ar' ? 'سالب ' : 'moins ' : '';
  const integer = BigInt(value);
  return negative + unsignedWords(integer < 0n ? -integer : integer, language);
}

export function amountToWords(value: number, language = 'fr', decimals = 2, currency = ''): string {
  if (!Number.isSafeInteger(value)) throw new RangeError('errors.overflow');
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 4) throw new RangeError('errors.invalid');
  const absolute = BigInt(value) < 0n ? -BigInt(value) : BigInt(value);
  const divisor = 10n ** BigInt(decimals);
  const negative = value < 0 ? language === 'en' ? 'minus ' : language === 'ar' ? 'سالب ' : 'moins ' : '';
  const whole = unsignedWords(absolute / divisor, language);
  const fraction = absolute % divisor;
  const conjunction = language === 'en' ? ' and ' : language === 'ar' ? ' و' : ' et ';
  return negative + whole + (currency ? ` ${currency}` : '') + (fraction ? `${conjunction}${unsignedWords(fraction, language)}/${divisor}` : '');
}

export const toWords = numberToWords;