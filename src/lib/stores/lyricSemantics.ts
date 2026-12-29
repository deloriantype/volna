/**
 * Strict word-boundary semantic icon engine for Volna Stage Studio.
 * Matches exact lowercase Cyrillic/Latin stems anchored at word start,
 * with explicit false-positive stopwords so words like "случайно", "точно",
 * "виноват", "мечта", "разбирай", "рядом" NEVER trigger bogus emojis.
 */

export type SemanticIconToken =
  | 'camera'
  | 'heart'
  | 'broken_heart'
  | 'fire'
  | 'star'
  | 'moon'
  | 'sun'
  | 'planet'
  | 'cloud_rain'
  | 'lightning'
  | 'snow'
  | 'crown'
  | 'diamond'
  | 'money'
  | 'car'
  | 'sneaker'
  | 'phone'
  | 'chat'
  | 'music'
  | 'headphones'
  | 'mic'
  | 'disc'
  | 'vinyl_disco'
  | 'eyes'
  | 'devil'
  | 'skull'
  | 'rose'
  | 'butterfly'
  | 'wine'
  | 'coffee'
  | 'city'
  | 'pin'
  | 'wave'
  | 'hourglass'
  | 'sparkles'
  | 'smirk';

const TOKEN_TO_EMOJI: Record<SemanticIconToken, string> = {
  camera: '📸',
  heart: '❤️',
  broken_heart: '💔',
  fire: '🔥',
  star: '⭐',
  moon: '🌙',
  sun: '☀️',
  planet: '🪐',
  cloud_rain: '🌧️',
  lightning: '⚡',
  snow: '❄️',
  crown: '👑',
  diamond: '💎',
  money: '💸',
  car: '🏎️',
  sneaker: '👟',
  phone: '📱',
  chat: '💬',
  music: '🎵',
  headphones: '🎧',
  mic: '🎤',
  disc: '💿',
  vinyl_disco: '🪩',
  eyes: '👁️',
  devil: '😈',
  skull: '💀',
  rose: '🌹',
  butterfly: '🦋',
  wine: '🍷',
  coffee: '☕',
  city: '🌆',
  pin: '📍',
  wave: '🌊',
  hourglass: '⏳',
  sparkles: '✨',
  smirk: '😏',
};

const STOPWORDS = new Set([
  'случайно', 'случай', 'скучай', 'скучно', 'отвечай', 'замечай', 'встречай', 'прощай', 'чайка',
  'виноват', 'виновата', 'виноваты', 'вину', 'вина', 'невинный',
  'мечта', 'мечты', 'мечтай', 'мечтать', 'мечтой',
  'точно', 'точка', 'точки', 'ночка', 'одиночка', 'конечно', 'срочно', 'прочно', 'ночно',
  'рядом', 'трудом', 'ходом', 'годом', 'домаш', 'домой', 'дома', 'удомо',
  'разбирай', 'убирай', 'собирай', 'забирай', 'играй', 'выиграй', 'край', 'края', 'сарай', 'трамвай',
  'включи', 'исключи', 'ключи', 'сложно', 'можно', 'множество', 'угроза', 'свобода',
  'картина', 'картинка', 'квартира', 'фиолетовый', 'юмор', 'просто', 'место', 'вместе',
  'светло', 'стало', 'знает', 'может', 'будет', 'только', 'очень', 'много', 'мало', 'потом',
  'сегодня', 'завтра', 'вчера', 'всегда', 'никогда', 'сейчас', 'снова', 'теперь',
  'прости', 'правда', 'потому', 'каждый', 'другой', 'какой', 'такой', 'который',
  'если', 'когда', 'чтобы', 'даже', 'ведь', 'будто', 'почти', 'просто', 'сразу',
  'light', 'nightmare', 'tonight', 'might', 'right', 'sight', 'fight', 'tight',
  'show', 'know', 'snowball', 'care', 'scarf', 'cart', 'card', 'carry', 'scare',
  'heat', 'wheat', 'cheat', 'great', 'meat', 'seat', 'beatle', 'staring', 'start',
  'win', 'window', 'winter', 'wind', 'wing', 'sing', 'single', 'ringing', 'bring',
]);

// Every regex is strictly anchored to start-of-word (^) with realistic endings
const STEM_RULES: [RegExp, SemanticIconToken][] = [
  // Sky / Space
  [/^(звезд|звёзд|star|stars|starlight|shooting)$/, 'star'],
  [/^(лун[аыуеой]|месяц|moon|moonlight|lunar)$/, 'moon'],
  [/^(солнц|рассвет|закат|sun|sunny|sunrise|sunset|daylight)$/, 'sun'],
  [/^(космос|галакт|орбит|планет|марс|space|galaxy|orbit|planet|mars|saturn)$/, 'planet'],
  [/^(дожд|ливень|шторм|гроз|rain|rainy|raining|storm|tears|слёз|слез|плач)/, 'cloud_rain'],
  [/^(молн|гром|разряд|искр|thunder|lightning|bolt|electric|shock)$/, 'lightning'],
  [/^(снег|лед|лёд|холод|мороз|зима|вьюг|snow|ice|icy|cold|frost|winter|freeze)$/, 'snow'],

  // Media / Tech / Music
  [/^(камер|фото|фотк|фотку|сним|снимок|вспыш|camera|photo|snap|flash|selfie|iphone|айфон|samson)$/, 'camera'],
  [/^(телефон|звон|номер|phone|call|calling|ring|dial)$/, 'phone'],
  [/^(сообщ|чат|напиш|письм|message|chat|text|dm|sms|talk|bubble)$/, 'chat'],
  [/^(микрофон|микр|пою|голос|mic|microphone|sing|singing|singer|voice)$/, 'mic'],
  [/^(наушн|headphone|headphones|трек|аудио|звук|sound|audio)$/, 'headphones'],
  [/^(музык|мелод|music|song|beat|bass|ритм|бит|бас)$/, 'music'],
  [/^(диск|винил|альбом|vinyl|album|cd|record)$/, 'disc'],
  [/^(клуб|диско|танц|рейв|disco|club|dance|dancing|rave|party)$/, 'vinyl_disco'],

  // Emotion / Body
  [/^(разбил|слом|heartbreak|broken|hurt|pain|шрам|scar|кровь|blood|пореж)/, 'broken_heart'],
  [/^(сердц|любов|любл|любим|heart|love|loving|lover|kiss|поцелу)$/, 'heart'],
  [/^(глаз|взгляд|смотр|вижу|eyes|eye|look|stare|gaze)$/, 'eyes'],
  [/^(огон|огонь|горит|горю|плам|пожар|fire|burn|burning|flame|lit|blaze)$/, 'fire'],
  [/^(дьявол|демон|черт|чёрт|devil|demon|evil|psycho|психопат)$/, 'devil'],
  [/^(череп|смерт|мертв|мёртв|умер|умрём|skull|dead|death|die)$/, 'skull'],
  [/^(роз[аыуе]|цветы|букет|rose|roses|flower|bloom|сакур|blossom)$/, 'rose'],
  [/^(бабоч|butterfly|butterflies)$/, 'butterfly'],

  // Fashion / Lifestyle / Luxury
  [/^(кросс|обув|туфл|кед|shoe|shoes|sneaker|boot|heels|jordan|nike|drip)$/, 'sneaker'],
  [/^(тачк|машин|авто|дрифт|гонк|bmw|benz|porsche|ferrari|lambo|car|cars|drive|drift|coupe)$/, 'car'],
  [/^(корон|корол|цар|босс|чемпион|crown|king|queen|royal|boss|champion|legend)$/, 'crown'],
  [/^(брилл|алмаз|кристалл|карат|diamond|diamonds|bling|jewel|chain|цепь)$/, 'diamond'],
  [/^(деньг|бабл|кэш|доллар|рубл|миллион|поллям|золот|богат|money|cash|dollar|rich|gold|million)$/, 'money'],

  // Drinks / Places / Time
  [/^(вино|бокал|шамп|wine|champagne|vodka|drunk|алко|пьян|бух|cocktail|коктейл)$/, 'wine'],
  [/^(кофе|латте|эспрессо|coffee|cafe|espresso|tea|чай|чаёк)$/, 'coffee'],
  [/^(город|улиц|проспект|москв|питер|уф[аыу]|city|street|avenue|downtown|metro|многоэтаж)$/, 'city'],
  [/^(карт|маршрут|точк|адрес|corner|map|pin|road|highway|дорог|мост)$/, 'pin'],
  [/^(океан|мор[еяю]|волн|пляж|берег|ocean|sea|wave|waves|beach)$/, 'wave'],
  [/^(врем[яе]|час[ыо]|минут|секунд|полноч|вечност|time|clock|midnight|forever|hour)$/, 'hourglass'],
  [/^(блеск|сиян|сияет|искра|shine|glow|sparkle|bright|magic|магия)$/, 'sparkles'],
  [/^(зеркал|отраж|силуэт|тень|тени|тенью)/, 'sparkles'],
  [/^(дым|сиг|сиги|пепел|табак|курю|куришь)/, 'fire'],
  [/^(выстрел|стрел|пул[яи]|прицел|пистол|ствол)/, 'lightning'],
  [/^(мама|мам|детств|родн)/, 'heart'],
  [/^(концерт|сцен[аеу]|толп[аеу]|зал$)/, 'mic'],
  [/^(ноч[ьию]|полноч|темнот|сон$|сны$)/, 'moon'],
  [/^(псих|диагноз|врать|ложь|фейк)/, 'smirk'],
  [/^(ухмыл|смех|смеёшь|улыб|smirk|smile|laugh|haha|wink)$/, 'smirk'],
];

const FALLBACK_POOL: SemanticIconToken[][] = [
  ['sparkles', 'star', 'moon', 'planet'],
  ['music', 'headphones', 'disc', 'sparkles'],
  ['fire', 'lightning', 'diamond', 'sparkles'],
  ['heart', 'moon', 'sparkles', 'city'],
];

function cleanToken(word: string): string {
  return String(word || '')
    .toLowerCase()
    .replace(/^[«»"'„“.,!?…:;()[\]{}—–-]+|[«»"'„“.,!?…:;()[\]{}—–-]+$/g, '')
    .trim();
}

export function detectWordIconToken(word: string): SemanticIconToken | null {
  const clean = cleanToken(word);
  if (clean.length < 3 || STOPWORDS.has(clean)) return null;
  for (const [re, token] of STEM_RULES) {
    if (re.test(clean)) return token;
  }
  return null;
}

export function iconTokenToEmoji(token: SemanticIconToken | null): string {
  return token ? TOKEN_TO_EMOJI[token] : '';
}

export function detectWordIcon(word: string): string {
  return iconTokenToEmoji(detectWordIconToken(word));
}

function collectUniqueTokens(text: string): SemanticIconToken[] {
  if (!text) return [];
  const found: SemanticIconToken[] = [];
  const seen = new Set<SemanticIconToken>();
  const words = text.split(/[\s/—–-]+/);
  for (const w of words) {
    const tk = detectWordIconToken(w);
    if (tk && !seen.has(tk)) {
      seen.add(tk);
      found.push(tk);
    }
  }
  return found;
}

export function detectLineIconTokens(
  lineText: string,
  trackTitle = '',
  allLyricsText = '',
  maxCount = 8
): SemanticIconToken[] {
  const result: SemanticIconToken[] = [];
  const seen = new Set<SemanticIconToken>();
  const push = (tokens: SemanticIconToken[]) => {
    for (const tk of tokens) {
      if (!seen.has(tk)) {
        seen.add(tk);
        result.push(tk);
      }
      if (result.length >= maxCount) return;
    }
  };
  push(collectUniqueTokens(lineText));
  if (result.length < maxCount && trackTitle) push(collectUniqueTokens(trackTitle));
  if (result.length < maxCount && allLyricsText) push(collectUniqueTokens(allLyricsText));
  if (result.length === 0) {
    let h = 0;
    const seed = trackTitle || lineText || 'volna';
    for (let i = 0; i < seed.length; i++) h = (h * 31 + seed.charCodeAt(i)) | 0;
    push(FALLBACK_POOL[Math.abs(h) % FALLBACK_POOL.length]);
  }
  return result.slice(0, maxCount);
}

export function detectLineIcons(
  lineText: string,
  trackTitle = '',
  allLyricsText = '',
  maxCount = 8
): string[] {
  return detectLineIconTokens(lineText, trackTitle, allLyricsText, maxCount).map(
    (t) => TOKEN_TO_EMOJI[t]
  );
}
