const STORAGE_KEY = 'scripter.web.prefs.v2';
const sealed = window.sealed || null;
const reach = sealed ? (path, opts) => sealed.ask(path, opts) : (path, opts) => fetch(path, opts);

const LANG_ORDER = ['auto', 'ko', 'ja', 'en'];

const NATIVE_LANG_NAMES = { ko: '한국어', ja: '日本語', en: 'English' };

const I18N = {
  ko: {
    pageTitle: 'Scripter · 실시간 자막 번역',
    liveStart: '라이브 시작하기',
    liveStop: '라이브 중지',
    idle: '대기 중',
    connecting: '연결 중...',
    detecting: '음성 감지 중...',
    liveIdle: '라이브 대기 중',
    liveActive: '인식 중',
    hudInput: '입력',
    hudSpeech: '음성',
    hudTranslate: '번역',
    srcLoopback: 'PC 재생음 (루프백)',
    srcBoth: 'PC 재생음 + 마이크',
    srcMic: '마이크만',
    srcLoopbackLong: 'PC 재생음 (루프백 · 화상회의 / 비디오 스트리밍)',
    srcBothLong: 'PC 재생음 + 마이크 동시 인식',
    langAuto: '자동',
    langKo: '한국어',
    langJa: '일본어',
    langEn: '영어',
    targetAuto: '자동 (한→일 / 일·영→한)',
    editArea: '영역 편집',
    settings: '설정',
    close: '닫기',
    clearCaptions: '출력된 자막 지우기',
    fullscreen: '전체화면',
    exitFullscreen: '전체화면 종료',
    tabDevices: '장치 · 모델',
    tabDesign: '디자인',
    tabLayout: '자막 영역',
    tabShortcuts: '단축키',
    tabReset: '초기화',
    appLanguage: '앱 언어 (메뉴 · 설정)',
    systemLangPrefix: '시스템 설정',
    audioInputSource: '오디오 입력 소스',
    loopbackDevice: '루프백 장비',
    loopbackHint: 'macOS 내장 루프백으로 별도 가상 드라이버 없이 화상회의·영상 소리를 바로 인식합니다.',
    micDevice: '마이크 장치',
    defaultMic: '기본 마이크',
    sttModel: '음성인식 모델',
    sttAutoOpt: '자동 (한·일·자동 → Whisper Turbo / 영어 → Parakeet-TDT-0.6B-v2)',
    sttAutoHint: '현재 자동 적용 모델',
    sttManualHint: '직접 선택한 모델',
    sttEnOnlySuffix: '영어 선택 시 가능',
    translationModel: '번역 모델 (로컬 MLX 직접 호출)',
    noLlmModel: '로컬 MLX 모델 없음',
    secBackground: '배경',
    bgColor: '배경 색상',
    bgBlack: '블랙',
    bgWhite: '화이트',
    bgGreen: '크로마 그린',
    bgBlue: '크로마 블루',
    captionOpacity: '자막 박스 배경 불투명도',
    secSrcCaption: '음성인식 자막 (원문)',
    secDstCaption: '번역 자막',
    font: '폰트',
    fontSystem: '시스템 고딕',
    fontSerif: '명조 (세리프)',
    fontMono: '고정폭 (모노스페이스)',
    fontSize: '글자 크기',
    textColor: '글자 색상',
    srcMaxLines: '음성인식 자막 최대 줄 수',
    dstMaxLines: '번역 자막 최대 줄 수',
    lineUnit: '줄',
    posPresetLabel: '위치 테마',
    posBottom: '아래',
    posTop: '위',
    posCenter: '중앙',
    posLeft: '왼쪽',
    posRight: '오른쪽',
    directEdit: '사각형 직접 편집',
    resetLayout: '하단 20% 기본위치로 초기화',
    resetShort: '기본 초기화',
    doneEdit: '편집 완료',
    shortcutHeading: '단축키 설정',
    shortcutHint: '입력 칸을 클릭한 뒤 원하는 단축키 조합을 누르세요 (ESC로 취소).',
    shortcutPrompt: '키 조합을 누르세요...',
    scToggleMic: '음성인식 (라이브 시작/중지)',
    scToggleTranslate: '번역 켜기/끄기',
    scClear: '출력된 자막 지우기',
    scCycleStt: '음성인식 언어 전환',
    scCycleTarget: '번역 언어 전환',
    resetShortcuts: '기본 단축키 복원',
    resetHint: '모든 색상, 폰트, 자막 위치, 단축키를 처음 상태로 되돌립니다.',
    resetAll: '모든 테마·설정 초기화',
    srcBoxTag: '음성인식 영역',
    dstBoxTag: '번역자막 영역',
    srcPreview: '음성인식 자막 미리보기 영역입니다.',
    dstPreview: '翻訳字幕プレビュー / Translated Subtitle Preview',
    toastPos: '자막 위치',
    toastTrOn: '번역 켜짐',
    toastTrOff: '번역 꺼짐',
    toastStt: '음성인식',
    toastTarget: '번역 언어',
    toastSource: '입력 소스',
    toastLoopback: '루프백 장비',
    toastUiLang: '앱 언어',
    lbSystem: '전체 시스템 오디오 (macOS 내장 루프백)',
    lbOutputPrefix: '출력 루프백 · ',
    lbInputPrefix: '입력 루프백 장치 · ',
    shortcutNone: '없음',
    micFallbackPrefix: '마이크',
    sttBackendMetal: '내장 Metal',
    sttBackendMlx: '직접 MLX',
    sttEnOnlyTag: '영어 전용',
    sttNotReady: '음성인식 모델 미로드',
    errGeneric: '오류',
  },
  ja: {
    pageTitle: 'Scripter · リアルタイム字幕翻訳',
    liveStart: 'ライブ開始',
    liveStop: 'ライブ停止',
    idle: '待機中',
    connecting: '接続中...',
    detecting: '音声検出中...',
    liveIdle: 'ライブ待機中',
    liveActive: '認識中',
    hudInput: '入力',
    hudSpeech: '音声',
    hudTranslate: '翻訳',
    srcLoopback: 'PC再生音 (ループバック)',
    srcBoth: 'PC再生音 + マイク',
    srcMic: 'マイクのみ',
    srcLoopbackLong: 'PC再生音 (ループバック・会議 / 動画配信)',
    srcBothLong: 'PC再生音 + マイク同時認識',
    langAuto: '自動',
    langKo: '韓国語',
    langJa: '日本語',
    langEn: '英語',
    targetAuto: '自動 (韓→日 / 日・英→韓)',
    editArea: 'エリア編集',
    settings: '設定',
    close: '閉じる',
    clearCaptions: '字幕を消去',
    fullscreen: '全画面',
    exitFullscreen: '全画面終了',
    tabDevices: '機器・モデル',
    tabDesign: 'デザイン',
    tabLayout: '字幕エリア',
    tabShortcuts: 'ショートカット',
    tabReset: 'リセット',
    appLanguage: 'アプリ言語 (メニュー・設定)',
    systemLangPrefix: 'システム設定',
    audioInputSource: 'オーディオ入力ソース',
    loopbackDevice: 'ループバック機器',
    loopbackHint: 'macOS内蔵ループバックにより仮想ドライバ不要で会議・動画の音声を認識します。',
    micDevice: 'マイク機器',
    defaultMic: 'デフォルトマイク',
    sttModel: '音声認識モデル',
    sttAutoOpt: '自動 (英語 → Parakeet-TDT-0.6B-v2 / その他 → Whisper Turbo)',
    sttAutoHint: '自動適用中のモデル',
    sttManualHint: '選択中のモデル',
    sttEnOnlySuffix: '英語選択時のみ',
    translationModel: '翻訳モデル (ローカルMLX直接実行)',
    noLlmModel: 'ローカルMLXモデルなし',
    secBackground: '背景',
    bgColor: '背景色',
    bgBlack: 'ブラック',
    bgWhite: 'ホワイト',
    bgGreen: 'クロマグリーン',
    bgBlue: 'クロマブルー',
    captionOpacity: '字幕ボックス背景の不透明度',
    secSrcCaption: '音声認識字幕 (原文)',
    secDstCaption: '翻訳字幕',
    font: 'フォント',
    fontSystem: 'システムゴシック',
    fontSerif: '明朝 (セリフ)',
    fontMono: '等幅 (モノスペース)',
    fontSize: '文字サイズ',
    textColor: '文字色',
    srcMaxLines: '音声認識字幕の最大行数',
    dstMaxLines: '翻訳字幕の最大行数',
    lineUnit: '行',
    posPresetLabel: '配置プリセット',
    posBottom: '下',
    posTop: '上',
    posCenter: '中央',
    posLeft: '左',
    posRight: '右',
    directEdit: '枠を直接編集',
    resetLayout: '下部20%の初期位置に戻す',
    resetShort: '初期化',
    doneEdit: '編集完了',
    shortcutHeading: 'ショートカット設定',
    shortcutHint: '入力欄をクリックしてキー組み合わせを押してください (ESCでキャンセル)。',
    shortcutPrompt: 'キーを入力してください...',
    scToggleMic: '音声認識 (開始/停止)',
    scToggleTranslate: '翻訳 オン/オフ',
    scClear: '表示中の字幕を消去',
    scCycleStt: '音声認識言語を切り替え',
    scCycleTarget: '翻訳言語を切り替え',
    resetShortcuts: 'ショートカットを初期化',
    resetHint: 'すべての色・フォント・配置・ショートカットを初期値に戻します。',
    resetAll: 'すべての設定を初期化',
    srcBoxTag: '音声認識エリア',
    dstBoxTag: '翻訳字幕エリア',
    srcPreview: '音声認識字幕のプレビューエリアです。',
    dstPreview: '번역 자막 미리보기 / Translated Subtitle Preview',
    toastPos: '字幕配置',
    toastTrOn: '翻訳オン',
    toastTrOff: '翻訳オフ',
    toastStt: '音声認識',
    toastTarget: '翻訳先',
    toastSource: '入力ソース',
    toastLoopback: 'ループバック機器',
    toastUiLang: 'アプリ言語',
    lbSystem: 'システム音声全体 (macOS内蔵ループバック)',
    lbOutputPrefix: '出力ループバック · ',
    lbInputPrefix: '入力ループバック · ',
    shortcutNone: 'なし',
    micFallbackPrefix: 'マイク',
    sttBackendMetal: '内蔵 Metal',
    sttBackendMlx: '直接 MLX',
    sttEnOnlyTag: '英語専用',
    sttNotReady: '音声認識モデル未読込',
    errGeneric: 'エラー',
  },
  en: {
    pageTitle: 'Scripter · Live Subtitle Translator',
    liveStart: 'Start Live',
    liveStop: 'Stop Live',
    idle: 'Idle',
    connecting: 'Connecting...',
    detecting: 'Listening...',
    liveIdle: 'Standby',
    liveActive: 'Active',
    hudInput: 'Input',
    hudSpeech: 'Speech',
    hudTranslate: 'Translate',
    srcLoopback: 'PC Audio (Loopback)',
    srcBoth: 'PC Audio + Mic',
    srcMic: 'Mic Only',
    srcLoopbackLong: 'PC Audio (Loopback · Meetings / Streaming)',
    srcBothLong: 'PC Audio + Microphone (Mixed)',
    langAuto: 'Auto',
    langKo: 'Korean',
    langJa: 'Japanese',
    langEn: 'English',
    targetAuto: 'Auto (KO→JA / JA·EN→KO)',
    editArea: 'Edit Area',
    settings: 'Settings',
    close: 'Close',
    clearCaptions: 'Clear Captions',
    fullscreen: 'Fullscreen',
    exitFullscreen: 'Exit Fullscreen',
    tabDevices: 'Devices & Models',
    tabDesign: 'Design',
    tabLayout: 'Caption Area',
    tabShortcuts: 'Shortcuts',
    tabReset: 'Reset',
    appLanguage: 'App Language (Menus & Settings)',
    systemLangPrefix: 'System Default',
    audioInputSource: 'Audio Input Source',
    loopbackDevice: 'Loopback Device',
    loopbackHint: 'Uses macOS built-in loopback to capture meetings and videos without virtual drivers.',
    micDevice: 'Microphone',
    defaultMic: 'Default Microphone',
    sttModel: 'Speech Recognition Model',
    sttAutoOpt: 'Auto (English → Parakeet-TDT-0.6B-v2 / Others → Whisper Turbo)',
    sttAutoHint: 'Active auto model',
    sttManualHint: 'Selected model',
    sttEnOnlySuffix: 'English only',
    translationModel: 'Translation Model (Direct Local MLX)',
    noLlmModel: 'No local MLX models',
    secBackground: 'Background',
    bgColor: 'Background Color',
    bgBlack: 'Black',
    bgWhite: 'White',
    bgGreen: 'Chroma Green',
    bgBlue: 'Chroma Blue',
    captionOpacity: 'Caption Box Opacity',
    secSrcCaption: 'Speech Captions (Source)',
    secDstCaption: 'Translation Captions',
    font: 'Font',
    fontSystem: 'System Sans',
    fontSerif: 'Serif',
    fontMono: 'Monospace',
    fontSize: 'Font Size',
    textColor: 'Text Color',
    srcMaxLines: 'Speech Caption Max Lines',
    dstMaxLines: 'Translation Max Lines',
    lineUnit: ' lines',
    posPresetLabel: 'Position Presets',
    posBottom: 'Bottom',
    posTop: 'Top',
    posCenter: 'Center',
    posLeft: 'Left',
    posRight: 'Right',
    directEdit: 'Edit Caption Boxes',
    resetLayout: 'Reset to Bottom 20%',
    resetShort: 'Reset',
    doneEdit: 'Done',
    shortcutHeading: 'Shortcuts',
    shortcutHint: 'Click an input and press a key combination (ESC to cancel).',
    shortcutPrompt: 'Press key combo...',
    scToggleMic: 'Toggle Speech Recognition',
    scToggleTranslate: 'Toggle Translation',
    scClear: 'Clear Captions',
    scCycleStt: 'Cycle Speech Language',
    scCycleTarget: 'Cycle Target Language',
    resetShortcuts: 'Reset Default Shortcuts',
    resetHint: 'Restore all colors, fonts, layout, and shortcuts to defaults.',
    resetAll: 'Reset All Settings',
    srcBoxTag: 'Speech Area',
    dstBoxTag: 'Translation Area',
    srcPreview: 'Speech caption preview area.',
    dstPreview: '번역 자막 미리보기 / 翻訳字幕プレビュー',
    toastPos: 'Position',
    toastTrOn: 'Translation On',
    toastTrOff: 'Translation Off',
    toastStt: 'Speech',
    toastTarget: 'Target',
    toastSource: 'Source',
    toastLoopback: 'Loopback',
    toastUiLang: 'App Language',
    lbSystem: 'All System Audio (macOS Built-in Loopback)',
    lbOutputPrefix: 'Output Loopback · ',
    lbInputPrefix: 'Input Loopback · ',
    shortcutNone: 'None',
    micFallbackPrefix: 'Microphone',
    sttBackendMetal: 'Built-in Metal',
    sttBackendMlx: 'Direct MLX',
    sttEnOnlyTag: 'English only',
    sttNotReady: 'Speech model not loaded',
    errGeneric: 'Error',
  },
};

function detectSystemUiLang() {
  const list = navigator.languages && navigator.languages.length
    ? navigator.languages
    : [navigator.language || 'en'];
  for (const raw of list) {
    const code = String(raw || '').toLowerCase();
    if (code.startsWith('ko')) return 'ko';
    if (code.startsWith('ja')) return 'ja';
    if (code.startsWith('en')) return 'en';
  }
  return 'en';
}

function resolveUiLang() {
  const pref = prefs.uiLang || 'system';
  if (pref === 'ko' || pref === 'ja' || pref === 'en') return pref;
  return detectSystemUiLang();
}

const SEALED_I18N_OVERRIDES = {
  ko: {
    srcLoopback: '루프백 (기기 입력)',
    srcBoth: '루프백 + 마이크',
    srcMic: '마이크만',
    srcLoopbackLong: '루프백 (iPad/iPhone 연결 오디오 입력)',
    srcBothLong: '루프백 + 마이크 (iPad/iPhone 입력 혼합)',
    loopbackHint: 'iPad/iPhone에 연결된 오디오 입력·루프백 장치에서 직접 수음합니다.',
    lbSystem: '기본 입력 장치 (iPad/iPhone)',
    defaultMic: '기본 마이크 (iPad/iPhone)',
  },
  ja: {
    srcLoopback: 'ループバック (端末入力)',
    srcBoth: 'ループバック + マイク',
    srcMic: 'マイクのみ',
    srcLoopbackLong: 'ループバック (iPad/iPhone 接続オーディオ入力)',
    srcBothLong: 'ループバック + マイク (端末入力ミックス)',
    loopbackHint: 'iPad/iPhone に接続されたオーディオ入力・ループバック機器から直接収音します。',
    lbSystem: 'デフォルト入力機器 (iPad/iPhone)',
    defaultMic: 'デフォルトマイク (iPad/iPhone)',
  },
  en: {
    srcLoopback: 'Loopback (Device Input)',
    srcBoth: 'Loopback + Mic',
    srcMic: 'Mic Only',
    srcLoopbackLong: 'Loopback (iPad/iPhone Audio Input)',
    srcBothLong: 'Loopback + Mic (Mixed Device Input)',
    loopbackHint: 'Captures directly from audio input / loopback devices connected to your iPad/iPhone.',
    lbSystem: 'Default Input Device (iPad/iPhone)',
    defaultMic: 'Default Microphone (iPad/iPhone)',
  },
};

function t(key) {
  const lang = resolveUiLang();
  if (sealed && SEALED_I18N_OVERRIDES[lang] && SEALED_I18N_OVERRIDES[lang][key]) {
    return SEALED_I18N_OVERRIDES[lang][key];
  }
  return (I18N[lang] && I18N[lang][key]) || I18N.ko[key] || key;
}

function localizeLoopbackLabel(id, rawLabel) {
  if (id === 'system') return t('lbSystem');
  if (rawLabel.startsWith('출력 루프백 · ')) return t('lbOutputPrefix') + rawLabel.slice('출력 루프백 · '.length);
  if (rawLabel.startsWith('입력 루프백 장치 · ')) return t('lbInputPrefix') + rawLabel.slice('입력 루프백 장치 · '.length);
  return rawLabel;
}

function getSttLabel(code) {
  return { auto: t('langAuto'), ko: t('langKo'), ja: t('langJa'), en: t('langEn') }[code] || code;
}

function getTargetLabel(code) {
  return { auto: t('targetAuto'), ko: t('langKo'), ja: t('langJa'), en: t('langEn') }[code] || code;
}

function getSourceLabel(code) {
  return { loopback: t('srcLoopback'), both: t('srcBoth'), mic: t('srcMic') }[code] || code;
}

function getPosLabel(key) {
  return { bottom: t('posBottom'), top: t('posTop'), center: t('posCenter'), left: t('posLeft'), right: t('posRight') }[key] || key;
}

const POSITION_PRESETS = {
  bottom: {
    src: { left: 5, top: 75, width: 90, height: 9.5 },
    dst: { left: 5, top: 85.5, width: 90, height: 9.5 },
  },
  top: {
    src: { left: 5, top: 5, width: 90, height: 9.5 },
    dst: { left: 5, top: 15.5, width: 90, height: 9.5 },
  },
  center: {
    src: { left: 5, top: 40, width: 90, height: 9.5 },
    dst: { left: 5, top: 50.5, width: 90, height: 9.5 },
  },
  left: {
    src: { left: 3, top: 22, width: 34, height: 26 },
    dst: { left: 3, top: 50, width: 34, height: 26 },
  },
  right: {
    src: { left: 63, top: 22, width: 34, height: 26 },
    dst: { left: 63, top: 50, width: 34, height: 26 },
  },
};

const DEFAULT_PREFS = {
  uiLang: 'system',
  audioSource: sealed ? 'mic' : 'loopback',
  loopbackDevice: sealed ? '' : 'system',
  sttLang: 'auto',
  targetLang: 'auto',
  translateEnabled: true,
  sttModel: 'auto',
  model: '',
  micId: '',
  bgColor: '#000000',
  captionOpacity: 20,
  srcFont: 'system-ui, -apple-system, "Apple SD Gothic Neo", "Hiragino Sans", sans-serif',
  srcSize: 28,
  srcColor: '#ffffff',
  srcMaxLines: 2,
  dstFont: 'system-ui, -apple-system, "Apple SD Gothic Neo", "Hiragino Sans", sans-serif',
  dstSize: 24,
  dstColor: '#fde047',
  dstMaxLines: 2,
  shortcuts: {
    toggleMic: 'CmdOrCtrl+Shift+L',
    clear: 'CmdOrCtrl+Shift+K',
    toggleTranslate: 'CmdOrCtrl+Shift+T',
    cycleStt: 'CmdOrCtrl+Shift+S',
    cycleTarget: 'CmdOrCtrl+Shift+D',
  },
  boxes: {
    src: { ...POSITION_PRESETS.bottom.src },
    dst: { ...POSITION_PRESETS.bottom.dst },
  },
};

const ALLOWED_FONTS = new Set([
  'system-ui, -apple-system, "Apple SD Gothic Neo", "Hiragino Sans", sans-serif',
  '"Apple SD Gothic Neo", "Noto Sans KR", sans-serif',
  '"Hiragino Sans", "Hiragino Kaku Gothic ProN", sans-serif',
  '"AppleMyungjo", "Hiragino Mincho ProN", Georgia, serif',
  'ui-monospace, "SF Mono", Menlo, monospace',
]);

function sanitizeHexColor(val, fallback) {
  return typeof val === 'string' && /^#[0-9a-fA-F]{6}$/.test(val) ? val : fallback;
}

function sanitizeFont(val, fallback) {
  return typeof val === 'string' && ALLOWED_FONTS.has(val) ? val : fallback;
}

function clampNum(val, min, max, fallback) {
  const n = Number(val);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
}

function sanitizeBox(raw, fallback) {
  const r = raw && typeof raw === 'object' ? raw : {};
  const width = clampNum(r.width, 15, 100, fallback.width);
  const height = clampNum(r.height, 5, 100, fallback.height);
  const left = clampNum(r.left, 0, 100 - width, fallback.left);
  const top = clampNum(r.top, 0, 100 - height, fallback.top);
  return { left, top, width, height };
}

function loadPrefs() {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) || '{}');
    const safeRaw = raw && typeof raw === 'object' ? raw : {};
    return {
      uiLang: ['system', 'ko', 'ja', 'en'].includes(safeRaw.uiLang) ? safeRaw.uiLang : DEFAULT_PREFS.uiLang,
      audioSource: ['loopback', 'both', 'mic'].includes(safeRaw.audioSource) ? safeRaw.audioSource : DEFAULT_PREFS.audioSource,
      loopbackDevice:
        typeof safeRaw.loopbackDevice === 'string'
        && safeRaw.loopbackDevice.length <= 256
        && !(sealed && (safeRaw.loopbackDevice === 'system' || safeRaw.loopbackDevice.startsWith('output:') || safeRaw.loopbackDevice.startsWith('input:')))
          ? safeRaw.loopbackDevice
          : DEFAULT_PREFS.loopbackDevice,
      sttLang: LANG_ORDER.includes(safeRaw.sttLang) ? safeRaw.sttLang : DEFAULT_PREFS.sttLang,
      targetLang: LANG_ORDER.includes(safeRaw.targetLang) ? safeRaw.targetLang : DEFAULT_PREFS.targetLang,
      translateEnabled: typeof safeRaw.translateEnabled === 'boolean' ? safeRaw.translateEnabled : DEFAULT_PREFS.translateEnabled,
      sttModel: typeof safeRaw.sttModel === 'string' && safeRaw.sttModel.length <= 256 ? safeRaw.sttModel : DEFAULT_PREFS.sttModel,
      model: typeof safeRaw.model === 'string' && safeRaw.model.length <= 256 ? safeRaw.model : DEFAULT_PREFS.model,
      micId: typeof safeRaw.micId === 'string' && safeRaw.micId.length <= 256 ? safeRaw.micId : DEFAULT_PREFS.micId,
      bgColor: sanitizeHexColor(safeRaw.bgColor, DEFAULT_PREFS.bgColor),
      captionOpacity: Math.round(clampNum(safeRaw.captionOpacity, 0, 100, DEFAULT_PREFS.captionOpacity)),
      srcFont: sanitizeFont(safeRaw.srcFont, DEFAULT_PREFS.srcFont),
      srcSize: Math.round(clampNum(safeRaw.srcSize, 14, 72, DEFAULT_PREFS.srcSize)),
      srcColor: sanitizeHexColor(safeRaw.srcColor, DEFAULT_PREFS.srcColor),
      srcMaxLines: Math.round(clampNum(safeRaw.srcMaxLines, 1, 6, DEFAULT_PREFS.srcMaxLines)),
      dstFont: sanitizeFont(safeRaw.dstFont, DEFAULT_PREFS.dstFont),
      dstSize: Math.round(clampNum(safeRaw.dstSize, 14, 72, DEFAULT_PREFS.dstSize)),
      dstColor: sanitizeHexColor(safeRaw.dstColor, DEFAULT_PREFS.dstColor),
      dstMaxLines: Math.round(clampNum(safeRaw.dstMaxLines, 1, 6, DEFAULT_PREFS.dstMaxLines)),
      shortcuts: {
        ...DEFAULT_PREFS.shortcuts,
        ...(safeRaw.shortcuts && typeof safeRaw.shortcuts === 'object' ? safeRaw.shortcuts : {}),
      },
      boxes: {
        src: sanitizeBox(safeRaw.boxes && safeRaw.boxes.src, DEFAULT_PREFS.boxes.src),
        dst: sanitizeBox(safeRaw.boxes && safeRaw.boxes.dst, DEFAULT_PREFS.boxes.dst),
      },
    };
  } catch {
    return structuredClone(DEFAULT_PREFS);
  }
}

let prefs = loadPrefs();
function savePrefs() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {}
}

// DOM Elements
const hud = document.getElementById('hud');
const hudHotspot = document.getElementById('hud-hotspot');
const micBtn = document.getElementById('mic-btn');
const statusDot = document.getElementById('status-dot');
const statusText = document.getElementById('status-text');
const levelFill = document.getElementById('level-fill');
const toastEl = document.getElementById('toast');

const uiLangSelect = document.getElementById('ui-lang-select');
const uiLangSystemOpt = document.getElementById('ui-lang-system-opt');
const audioSourceEl = document.getElementById('audio-source');
const audioSourceOpt = document.getElementById('audio-source-opt');
const loopbackSelect = document.getElementById('loopback-select');

const sttLangEl = document.getElementById('stt-lang');
const translateToggleEl = document.getElementById('translate-toggle');
const targetLangEl = document.getElementById('target-lang');

const editLayoutBtn = document.getElementById('edit-layout-btn');
const drawerEditLayoutBtn = document.getElementById('drawer-edit-layout-btn');
const doneEditBtn = document.getElementById('done-edit-btn');
const editBanner = document.getElementById('edit-banner');
const resetLayoutBtn = document.getElementById('reset-layout-btn');
const resetLayoutInlineBtn = document.getElementById('reset-layout-inline-btn');
const resetShortcutsBtn = document.getElementById('reset-shortcuts-btn');
const resetAllBtn = document.getElementById('reset-all-btn');

const scToggleMicEl = document.getElementById('sc-toggle-mic');
const scClearEl = document.getElementById('sc-clear');
const scToggleTranslateEl = document.getElementById('sc-toggle-translate');
const scCycleSttEl = document.getElementById('sc-cycle-stt');
const scCycleTargetEl = document.getElementById('sc-cycle-target');

const settingsBtn = document.getElementById('settings-btn');
const closeSettingsBtn = document.getElementById('close-settings-btn');
const settingsDrawer = document.getElementById('settings-drawer');
const settingsBackdrop = document.getElementById('settings-backdrop');
const clearBtn = document.getElementById('clear-btn');
const fullscreenBtn = document.getElementById('fullscreen-btn');

const micSelect = document.getElementById('mic-select');
const sttModelSelect = document.getElementById('stt-model-select');
const sttModelHint = document.getElementById('stt-model-hint');
const modelSelect = document.getElementById('model-select');

const bgColorEl = document.getElementById('bg-color');
const captionOpacityEl = document.getElementById('caption-opacity');
const captionOpacityVal = document.getElementById('caption-opacity-val');
const srcFontEl = document.getElementById('src-font');
const srcSizeEl = document.getElementById('src-size');
const srcSizeVal = document.getElementById('src-size-val');
const srcColorEl = document.getElementById('src-color');
const srcMaxLinesEl = document.getElementById('src-max-lines');
const srcMaxLinesVal = document.getElementById('src-max-lines-val');
const dstFontEl = document.getElementById('dst-font');
const dstSizeEl = document.getElementById('dst-size');
const dstSizeVal = document.getElementById('dst-size-val');
const dstColorEl = document.getElementById('dst-color');
const dstMaxLinesEl = document.getElementById('dst-max-lines');
const dstMaxLinesVal = document.getElementById('dst-max-lines-val');

const srcBox = document.getElementById('src-box');
const dstBox = document.getElementById('dst-box');
const srcLine = document.getElementById('src-line');
const dstLine = document.getElementById('dst-line');

// Runtime state
let running = false;
let starting = false;
let sessionGen = 0;
let editingLayout = false;
let availableSttModels = [];
let availableLoopbackDevices = [];
let availableLlmModels = [];
let availableMics = [];
let ws = null;
let sealedLiveId = null;
let sealedAbort = null;
let sealedPcmTimer = 0;
let sealedPcmQueue = [];
let sealedSeq = 0;
let sealedFullscreen = false;
let audioCtx = null;
let mediaStream = null;
let workletNode = null;
let analyser = null;
let meterRaf = 0;
let toastTimer = 0;

// Structured ordered final utterances so overlapping translations never drop or wipe live captions
const MAX_FINAL_ITEMS = 12;
let finalItems = [];
let liveSrc = '';
let liveDst = '';
let activeSeq = 0;
let clearedBeforeSeq = 0;

function showToast(msg) {
  if (!toastEl) return;
  toastEl.textContent = msg;
  toastEl.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastEl.hidden = true;
  }, 1600);
}

function cancelShortcutRecording() {
  if (!recordingShortcutKey) return;
  recordingShortcutKey = null;
  document.querySelectorAll('.shortcut-input').forEach((inp) => inp.classList.remove('recording'));
  renderShortcutInputs();
}

// Settings modal open/close & category tabs
function setSettingsOpen(open) {
  settingsDrawer.hidden = !open;
  settingsBackdrop.hidden = !open;
  if (open) {
    setEditMode(false);
    showHud(false);
    loadLoopbackDevices();
  } else {
    cancelShortcutRecording();
    scheduleHudHide();
  }
}

document.querySelectorAll('.settings-nav .nav-item').forEach((btn) => {
  btn.addEventListener('click', () => {
    cancelShortcutRecording();
    const tab = btn.dataset.tab;
    document.querySelectorAll('.settings-nav .nav-item').forEach((b) => b.classList.toggle('active', b === btn));
    document.querySelectorAll('.settings-pane .tab-panel').forEach((p) => p.classList.toggle('active', p.dataset.panel === tab));
  });
});

settingsBackdrop.addEventListener('click', () => setSettingsOpen(false));

function setCssVar(name, value) {
  const root = document.documentElement.style;
  if (root.getPropertyValue(name) !== value) {
    root.setProperty(name, value);
  }
}

function applyUiLanguage() {
  const lang = resolveUiLang();
  document.documentElement.lang = lang;
  document.title = t('pageTitle');
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    const key = el.dataset.i18n;
    if (key) el.textContent = t(key);
  });
  if (uiLangSystemOpt) {
    const sys = detectSystemUiLang();
    uiLangSystemOpt.textContent = `${t('systemLangPrefix')} (${NATIVE_LANG_NAMES[sys] || sys})`;
  }
  if (uiLangSelect) {
    uiLangSelect.value = prefs.uiLang || 'system';
  }
  if (targetLangEl) targetLangEl.setAttribute('aria-label', t('toastTarget'));
  if (settingsDrawer) settingsDrawer.setAttribute('aria-label', t('settings'));
  micBtn.textContent = running ? t('liveStop') : t('liveStart');
  if (!running) {
    statusText.textContent = t('idle');
  } else {
    statusText.textContent = `${getSourceLabel(prefs.audioSource)} ${t('liveActive')}`;
  }
  updateFullscreenButton();
  renderSttModelOptions();
  renderLoopbackOptions();
  renderMicOptions();
  renderLlmModelOptions();
}

function applyThemeAndControls() {
  applyUiLanguage();
  setCssVar('--bg', prefs.bgColor);
  setCssVar('--caption-bg-alpha', String((prefs.captionOpacity ?? 20) / 100));
  setCssVar('--src-font', prefs.srcFont);
  setCssVar('--src-size', `${prefs.srcSize}px`);
  setCssVar('--src-color', prefs.srcColor);
  setCssVar('--src-max-lines', String(prefs.srcMaxLines ?? 2));
  setCssVar('--dst-font', prefs.dstFont);
  setCssVar('--dst-size', `${prefs.dstSize}px`);
  setCssVar('--dst-color', prefs.dstColor);
  setCssVar('--dst-max-lines', String(prefs.dstMaxLines ?? 2));

  audioSourceEl.value = prefs.audioSource || 'loopback';
  audioSourceOpt.value = prefs.audioSource || 'loopback';

  sttLangEl.value = prefs.sttLang;
  translateToggleEl.checked = Boolean(prefs.translateEnabled);
  targetLangEl.value = prefs.targetLang;
  targetLangEl.disabled = !prefs.translateEnabled;

  bgColorEl.value = prefs.bgColor;
  captionOpacityEl.value = String(prefs.captionOpacity ?? 20);
  captionOpacityVal.textContent = String(prefs.captionOpacity ?? 20);
  srcFontEl.value = prefs.srcFont;
  srcSizeEl.value = String(prefs.srcSize);
  srcSizeVal.textContent = String(prefs.srcSize);
  srcColorEl.value = prefs.srcColor;
  srcMaxLinesEl.value = String(prefs.srcMaxLines ?? 2);
  srcMaxLinesVal.textContent = String(prefs.srcMaxLines ?? 2);
  dstFontEl.value = prefs.dstFont;
  dstSizeEl.value = String(prefs.dstSize);
  dstSizeVal.textContent = String(prefs.dstSize);
  dstColorEl.value = prefs.dstColor;
  dstMaxLinesEl.value = String(prefs.dstMaxLines ?? 2);
  dstMaxLinesVal.textContent = String(prefs.dstMaxLines ?? 2);

  renderShortcutInputs();
  renderSttModelOptions();

  applyBoxRect('src', srcBox);
  applyBoxRect('dst', dstBox);
  syncHudSelectButtons();
  renderSubtitles();
}

function formatShortcutDisplay(accel) {
  if (!accel) return t('shortcutNone');
  return accel
    .replace(/CmdOrCtrl/g, '⌘')
    .replace(/Command/g, '⌘')
    .replace(/Shift/g, '⇧')
    .replace(/Alt|Option/g, '⌥')
    .replace(/Control|Ctrl/g, '⌃')
    .replace(/\+/g, ' ');
}

function renderShortcutInputs() {
  scToggleMicEl.value = formatShortcutDisplay(prefs.shortcuts.toggleMic);
  scClearEl.value = formatShortcutDisplay(prefs.shortcuts.clear);
  scToggleTranslateEl.value = formatShortcutDisplay(prefs.shortcuts.toggleTranslate);
  scCycleSttEl.value = formatShortcutDisplay(prefs.shortcuts.cycleStt);
  scCycleTargetEl.value = formatShortcutDisplay(prefs.shortcuts.cycleTarget);
}

function keyEventToAccel(e) {
  const modOnly = ['Meta', 'Control', 'Shift', 'Alt'];
  if (modOnly.includes(e.key)) return null;
  const parts = [];
  if (e.metaKey || e.ctrlKey) parts.push('CmdOrCtrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  if (!parts.length) return null;

  let key = '';
  if (e.code && e.code.startsWith('Key')) key = e.code.slice(3).toUpperCase();
  else if (e.code && e.code.startsWith('Digit')) key = e.code.slice(5);
  else if (e.code === 'Space') key = 'Space';
  else if (/^F([1-9]|1[0-2])$/.test(e.key)) key = e.key;
  else if (e.key.length === 1 && /[a-zA-Z0-9]/.test(e.key)) key = e.key.toUpperCase();
  else return null;

  parts.push(key);
  return parts.join('+');
}

let recordingShortcutKey = null;

function bindShortcutInput(el, prefKey) {
  if (!el) return;
  el.addEventListener('click', () => {
    document.querySelectorAll('.shortcut-input').forEach((inp) => inp.classList.remove('recording'));
    recordingShortcutKey = prefKey;
    el.classList.add('recording');
    el.value = t('shortcutPrompt');
  });
}

bindShortcutInput(scToggleMicEl, 'toggleMic');
bindShortcutInput(scClearEl, 'clear');
bindShortcutInput(scToggleTranslateEl, 'toggleTranslate');
bindShortcutInput(scCycleSttEl, 'cycleStt');
bindShortcutInput(scCycleTargetEl, 'cycleTarget');

function applyPositionPreset(key) {
  const preset = POSITION_PRESETS[key];
  if (!preset) return;
  prefs.boxes = {
    src: { ...preset.src },
    dst: { ...preset.dst },
  };
  savePrefs();
  applyThemeAndControls();
  showToast(`${t('toastPos')}: ${getPosLabel(key)}`);
}

function toggleTranslate(forceVal) {
  prefs.translateEnabled = typeof forceVal === 'boolean' ? forceVal : !prefs.translateEnabled;
  if (!prefs.translateEnabled) {
    finalItems = finalItems.map((it) => ({ ...it, dst: '' }));
    liveDst = '';
  }
  savePrefs();
  applyThemeAndControls();
  pushConfig();
  showToast(prefs.translateEnabled ? t('toastTrOn') : t('toastTrOff'));
}

function cycleSttLang() {
  const idx = LANG_ORDER.indexOf(prefs.sttLang);
  prefs.sttLang = LANG_ORDER[(idx + 1) % LANG_ORDER.length];
  savePrefs();
  applyThemeAndControls();
  pushConfig();
  showToast(`${t('toastStt')}: ${getSttLabel(prefs.sttLang)}`);
}

function cycleTargetLang() {
  const idx = LANG_ORDER.indexOf(prefs.targetLang);
  prefs.targetLang = LANG_ORDER[(idx + 1) % LANG_ORDER.length];
  savePrefs();
  applyThemeAndControls();
  pushConfig();
  showToast(`${t('toastTarget')}: ${getTargetLabel(prefs.targetLang)}`);
}

document.addEventListener('keydown', (e) => {
  if (recordingShortcutKey) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') {
      recordingShortcutKey = null;
      document.querySelectorAll('.shortcut-input').forEach((inp) => inp.classList.remove('recording'));
      renderShortcutInputs();
      return;
    }
    const accel = keyEventToAccel(e);
    if (!accel) return;
    prefs.shortcuts[recordingShortcutKey] = accel;
    recordingShortcutKey = null;
    document.querySelectorAll('.shortcut-input').forEach((inp) => inp.classList.remove('recording'));
    savePrefs();
    renderShortcutInputs();
    return;
  }

  if (e.key === 'Escape') {
    if (!settingsDrawer.hidden) {
      setSettingsOpen(false);
      return;
    }
    if (editingLayout) {
      setEditMode(false);
      return;
    }
  }

  const accel = keyEventToAccel(e);
  if (!accel) return;
  if (accel === prefs.shortcuts.toggleMic) {
    e.preventDefault();
    if (running) stop();
    else start();
  } else if (accel === prefs.shortcuts.clear) {
    e.preventDefault();
    clearSubtitles();
  } else if (accel === prefs.shortcuts.toggleTranslate) {
    e.preventDefault();
    toggleTranslate();
  } else if (accel === prefs.shortcuts.cycleStt) {
    e.preventDefault();
    cycleSttLang();
  } else if (accel === prefs.shortcuts.cycleTarget) {
    e.preventDefault();
    cycleTargetLang();
  }
});

function applyBoxRect(key, el) {
  const r = prefs.boxes[key];
  el.style.left = `${r.left}%`;
  el.style.top = `${r.top}%`;
  el.style.width = `${r.width}%`;
  el.style.height = `${r.height}%`;
  const dims = el.querySelector('.box-dims');
  if (dims) {
    dims.textContent = `${Math.round(r.left)}%, ${Math.round(r.top)}% · ${Math.round(r.width)}×${Math.round(r.height)}%`;
  }
}

function resolveAutoSttModel() {
  if (prefs.sttLang === 'en' && availableSttModels.some((m) => m.id === 'parakeet-tdt-0.6b-v2')) {
    return 'parakeet-tdt-0.6b-v2';
  }
  const turbo = availableSttModels.find((m) => m.id.includes('large-v3-turbo'))
    || availableSttModels.find((m) => !m.english_only);
  return turbo ? turbo.id : '';
}

function activeSttModel() {
  const chosen = prefs.sttModel || 'auto';
  if (chosen === 'auto') {
    return resolveAutoSttModel();
  }
  const entry = availableSttModels.find((m) => m.id === chosen);
  if (entry && entry.english_only && prefs.sttLang !== 'en') {
    return resolveAutoSttModel();
  }
  return chosen;
}

function formatSttModelLabel(m) {
  const base = m.label || m.id;
  const backendTag = m.backend === 'parakeet' ? t('sttBackendMlx') : t('sttBackendMetal');
  const suffix = m.english_only ? `${t('sttEnOnlyTag')} · ${backendTag}` : backendTag;
  return `${base} (${suffix})`;
}

function renderSttModelOptions() {
  const isEn = prefs.sttLang === 'en';
  sttModelSelect.innerHTML = '';

  const autoOpt = document.createElement('option');
  autoOpt.value = 'auto';
  autoOpt.textContent = t('sttAutoOpt');
  sttModelSelect.appendChild(autoOpt);

  for (const m of availableSttModels) {
    const opt = document.createElement('option');
    opt.value = m.id;
    const disabled = !isEn && Boolean(m.english_only);
    opt.disabled = disabled;
    const lbl = formatSttModelLabel(m);
    opt.textContent = disabled ? `${lbl} — ${t('sttEnOnlySuffix')}` : lbl;
    sttModelSelect.appendChild(opt);
  }

  const desired = prefs.sttModel || 'auto';
  const valid = [...sttModelSelect.options].some((o) => o.value === desired && !o.disabled);
  sttModelSelect.value = valid ? desired : 'auto';

  const resolved = activeSttModel();
  sttModelHint.textContent = sttModelSelect.value === 'auto'
    ? `${t('sttAutoHint')}: ${resolved || t('langAuto')}`
    : `${t('sttManualHint')}: ${resolved || sttModelSelect.value}`;
}

function currentConfigPayload() {
  return {
    model: modelSelect.value || prefs.model,
    stt_model: activeSttModel(),
    stt_lang: prefs.sttLang,
    target_lang: prefs.targetLang,
    translate_enabled: Boolean(prefs.translateEnabled),
    audio_source: prefs.audioSource || 'loopback',
    loopback_device: prefs.loopbackDevice || 'system',
  };
}

function pushConfig() {
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify({
      type: 'config',
      ...currentConfigPayload(),
    }));
  } else if (sealed && sealedLiveId) {
    reach(`/api/live/${sealedLiveId}/config`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(currentConfigPayload()),
    }).catch(() => {});
  }
}

// Subtitle rendering with overflow cut & restart
function fitBlock(boxEl, lineEl, text) {
  lineEl.textContent = text;
  if (!text) return '';
  let trimmed = text;
  while (
    trimmed.length > 4 &&
    (lineEl.scrollHeight > lineEl.clientHeight + 1 || boxEl.scrollHeight > boxEl.clientHeight + 1)
  ) {
    const spaceIdx = trimmed.indexOf(' ');
    trimmed = spaceIdx > 0 && spaceIdx < trimmed.length - 1
      ? trimmed.slice(spaceIdx + 1)
      : trimmed.slice(Math.max(1, Math.floor(trimmed.length * 0.25)));
    lineEl.textContent = trimmed;
  }
  return trimmed;
}

function renderOne(boxEl, lineEl, committed, live, previewText, visible) {
  boxEl.classList.toggle('box-hidden', !visible && !editingLayout);
  const combined = [committed, live].filter(Boolean).join(' ').trim();

  if (!combined) {
    if (editingLayout) {
      boxEl.classList.add('has-text');
      lineEl.textContent = previewText;
    } else {
      boxEl.classList.remove('has-text');
      lineEl.textContent = '';
    }
    return;
  }

  boxEl.classList.add('has-text');
  lineEl.textContent = combined;

  const overflow =
    lineEl.scrollHeight > lineEl.clientHeight + 1 ||
    boxEl.scrollHeight > boxEl.clientHeight + 1;

  if (overflow) {
    // Non-destructive display fit: show latest live segment or trim from start without corrupting stored utterances
    const preferred = live || combined;
    fitBlock(boxEl, lineEl, preferred);
  }
}

function renderSubtitles() {
  const committedSrc = finalItems.map((it) => it.src).filter(Boolean).join(' ').trim();
  const committedDst = finalItems.map((it) => it.dst).filter(Boolean).join(' ').trim();

  renderOne(srcBox, srcLine, committedSrc, liveSrc, t('srcPreview'), true);
  renderOne(
    dstBox,
    dstLine,
    committedDst,
    liveDst,
    t('dstPreview'),
    Boolean(prefs.translateEnabled),
  );
}

function clearSubtitles() {
  clearedBeforeSeq = Math.max(clearedBeforeSeq, activeSeq);
  finalItems = [];
  liveSrc = '';
  liveDst = '';
  renderSubtitles();
}

// Draggable & Resizable Rectangle Editor
function setEditMode(on) {
  editingLayout = on;
  document.body.classList.toggle('editing-layout', on);
  editBanner.hidden = !on;
  editLayoutBtn.classList.toggle('active', on);
  if (on) {
    settingsDrawer.hidden = true;
    settingsBackdrop.hidden = true;
    showHud(false);
  }
  renderSubtitles();
}

function setupBoxInteraction(key, boxEl) {
  boxEl.addEventListener('pointerdown', (e) => {
    if (!editingLayout) return;
    e.preventDefault();
    const handle = e.target.closest('.resize-handle');
    const dir = handle ? handle.dataset.dir : 'move';
    const startX = e.clientX;
    const startY = e.clientY;
    const startRect = { ...prefs.boxes[key] };
    const vw = window.innerWidth || 1;
    const vh = window.innerHeight || 1;
    const minW = 15;
    const minH = 5;

    boxEl.setPointerCapture(e.pointerId);

    const onMove = (ev) => {
      const dxPct = ((ev.clientX - startX) / vw) * 100;
      const dyPct = ((ev.clientY - startY) / vh) * 100;
      let { left, top, width, height } = startRect;

      if (dir === 'move') {
        left = Math.max(0, Math.min(100 - width, left + dxPct));
        top = Math.max(0, Math.min(100 - height, top + dyPct));
      } else {
        if (dir.includes('e')) width = Math.max(minW, Math.min(100 - left, width + dxPct));
        if (dir.includes('s')) height = Math.max(minH, Math.min(100 - top, height + dyPct));
        if (dir.includes('w')) {
          const nextLeft = Math.max(0, Math.min(left + width - minW, left + dxPct));
          width = width + (left - nextLeft);
          left = nextLeft;
        }
        if (dir.includes('n')) {
          const nextTop = Math.max(0, Math.min(top + height - minH, top + dyPct));
          height = height + (top - nextTop);
          top = nextTop;
        }
      }

      prefs.boxes[key] = {
        left: Math.round(left * 10) / 10,
        top: Math.round(top * 10) / 10,
        width: Math.round(width * 10) / 10,
        height: Math.round(height * 10) / 10,
      };
      applyBoxRect(key, boxEl);
      renderSubtitles();
    };

    const onUp = () => {
      boxEl.removeEventListener('pointermove', onMove);
      boxEl.removeEventListener('pointerup', onUp);
      boxEl.removeEventListener('pointercancel', onUp);
      savePrefs();
    };

    boxEl.addEventListener('pointermove', onMove);
    boxEl.addEventListener('pointerup', onUp);
    boxEl.addEventListener('pointercancel', onUp);
  });
}

setupBoxInteraction('src', srcBox);
setupBoxInteraction('dst', dstBox);

// Fullscreen HUD Auto-Hide + Hover / Touch Reveal
let hudHideTimer = 0;

function isFullscreen() {
  if (sealed) return sealedFullscreen;
  return Boolean(
    document.fullscreenElement ||
    document.webkitFullscreenElement ||
    (window.innerHeight >= screen.height - 2 && window.innerWidth >= screen.width - 2),
  );
}

function scheduleHudHide() {
  clearTimeout(hudHideTimer);
  if (
    !isFullscreen() ||
    editingLayout ||
    !settingsDrawer.hidden ||
    Boolean(activeHudMenu) ||
    (document.activeElement && hud.contains(document.activeElement) && document.activeElement.tagName === 'SELECT')
  ) {
    hud.classList.remove('hud-hidden');
    return;
  }
  hudHideTimer = setTimeout(() => {
    if (
      isFullscreen() &&
      !editingLayout &&
      settingsDrawer.hidden &&
      !activeHudMenu &&
      !(document.activeElement && hud.contains(document.activeElement) && document.activeElement.tagName === 'SELECT')
    ) {
      hud.classList.add('hud-hidden');
    }
  }, 1800);
}

function showHud(autoHide = true) {
  hud.classList.remove('hud-hidden');
  clearTimeout(hudHideTimer);
  if (autoHide) scheduleHudHide();
}

function updateFullscreenButton() {
  const fs = isFullscreen();
  fullscreenBtn.textContent = fs ? t('exitFullscreen') : t('fullscreen');
  if (fs) scheduleHudHide();
  else showHud(false);
}

if (sealed && typeof sealed.onFullscreenChange === 'function') {
  sealed.onFullscreenChange((full) => {
    sealedFullscreen = Boolean(full);
    updateFullscreenButton();
    renderSubtitles();
  });
}

document.addEventListener('fullscreenchange', updateFullscreenButton);
document.addEventListener('webkitfullscreenchange', updateFullscreenButton);
window.addEventListener('resize', () => {
  if (isFullscreen()) scheduleHudHide();
  else showHud(false);
  renderSubtitles();
});

document.addEventListener('pointermove', (e) => {
  if (!isFullscreen()) return;
  if (e.clientY <= 56) {
    showHud(false);
  } else if (!hud.matches(':hover') && settingsDrawer.hidden && !editingLayout) {
    scheduleHudHide();
  }
});

hud.addEventListener('pointerenter', () => showHud(false));
hud.addEventListener('pointerleave', () => scheduleHudHide());

const revealOnTouch = (e) => {
  const y = e.touches && e.touches[0] ? e.touches[0].clientY : e.clientY;
  if (y <= 64) showHud(true);
};
hudHotspot.addEventListener('touchstart', () => showHud(true), { passive: true });
document.addEventListener('touchstart', revealOnTouch, { passive: true });

// 두 손가락 터치로 전체화면 진입 / 종료 토글
let twoFingerTap = null;
document.addEventListener('touchstart', (e) => {
  if (!settingsDrawer.hidden || editingLayout || activeHudMenu) {
    twoFingerTap = null;
    return;
  }
  if (e.touches.length === 2) {
    const a = e.touches[0];
    const b = e.touches[1];
    twoFingerTap = {
      at: Date.now(),
      ax: a.clientX,
      ay: a.clientY,
      bx: b.clientX,
      by: b.clientY,
      moved: false,
    };
  } else if (e.touches.length > 2) {
    twoFingerTap = null;
  }
}, { passive: true });

document.addEventListener('touchmove', (e) => {
  if (!twoFingerTap) return;
  if (e.touches.length === 2) {
    const a = e.touches[0];
    const b = e.touches[1];
    if (
      Math.hypot(a.clientX - twoFingerTap.ax, a.clientY - twoFingerTap.ay) > 28 ||
      Math.hypot(b.clientX - twoFingerTap.bx, b.clientY - twoFingerTap.by) > 28
    ) {
      twoFingerTap.moved = true;
    }
  }
}, { passive: true });

document.addEventListener('touchend', (e) => {
  if (!twoFingerTap) return;
  if (e.touches.length === 0) {
    const ok = !twoFingerTap.moved && Date.now() - twoFingerTap.at < 450;
    twoFingerTap = null;
    if (ok) {
      toggleFullscreenMode();
    }
  }
}, { passive: true });

document.addEventListener('touchcancel', () => {
  twoFingerTap = null;
}, { passive: true });

function toggleFullscreenMode() {
  if (sealed && typeof sealed.setFullscreen === 'function') {
    sealed.setFullscreen(!sealedFullscreen);
    return;
  }
  const docEl = document.documentElement;
  if (document.fullscreenElement || document.webkitFullscreenElement) {
    (document.exitFullscreen || document.webkitExitFullscreen).call(document);
  } else if (docEl.requestFullscreen) {
    docEl.requestFullscreen().catch(() => {});
  } else if (docEl.webkitRequestFullscreen) {
    docEl.webkitRequestFullscreen();
  }
}

fullscreenBtn.addEventListener('click', toggleFullscreenMode);

// iPadOS Safari 샌드박스 iframe에서도 풀다운 메뉴가 확실히 열리도록 HUD select를 커스텀 팝오버로 보강한다
const hudSelectMap = new Map();
let activeHudMenu = null;

function closeHudSelectMenu() {
  if (activeHudMenu) {
    activeHudMenu.remove();
    activeHudMenu = null;
    scheduleHudHide();
  }
}

function syncHudSelectButtons() {
  hudSelectMap.forEach((btn, sel) => {
    const opt = sel.options[sel.selectedIndex];
    btn.textContent = opt ? opt.textContent : '';
    btn.classList.toggle('is-dimmed', Boolean(sel.disabled));
  });
}

function enhanceHudSelect(sel, onPickBeforeChange) {
  if (!sel || !sealed) return;
  const btn = document.createElement('button');
  btn.type = 'button';
  btn.className = 'hud-select-btn';
  btn.setAttribute('aria-haspopup', 'listbox');
  sel.hidden = true;
  sel.insertAdjacentElement('afterend', btn);
  hudSelectMap.set(sel, btn);

  btn.addEventListener('click', (e) => {
    e.stopPropagation();
    const wasThis = activeHudMenu && activeHudMenu.dataset.forId === sel.id;
    closeHudSelectMenu();
    if (wasThis) return;

    const menu = document.createElement('div');
    menu.className = 'hud-select-menu';
    menu.dataset.forId = sel.id;
    menu.setAttribute('role', 'listbox');

    for (const opt of sel.options) {
      if (opt.disabled) continue;
      const item = document.createElement('button');
      item.type = 'button';
      item.className = 'hud-select-item' + (opt.value === sel.value ? ' active' : '');
      item.textContent = opt.textContent;
      item.addEventListener('click', (ev) => {
        ev.stopPropagation();
        if (onPickBeforeChange) onPickBeforeChange();
        sel.value = opt.value;
        sel.dispatchEvent(new Event('change', { bubbles: true }));
        syncHudSelectButtons();
        closeHudSelectMenu();
      });
      menu.appendChild(item);
    }

    document.body.appendChild(menu);
    const rect = btn.getBoundingClientRect();
    const mw = menu.offsetWidth || 180;
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - mw - 8));
    const top = Math.min(rect.bottom + 6, window.innerHeight - Math.min(menu.offsetHeight || 200, 260) - 8);
    menu.style.left = `${left}px`;
    menu.style.top = `${Math.max(8, top)}px`;
    activeHudMenu = menu;
    showHud(false);
  });
}

document.addEventListener('click', (e) => {
  if (activeHudMenu && !activeHudMenu.contains(e.target)) {
    closeHudSelectMenu();
  }
});

enhanceHudSelect(audioSourceEl);
enhanceHudSelect(sttLangEl);
enhanceHudSelect(targetLangEl, () => {
  if (!prefs.translateEnabled) {
    prefs.translateEnabled = true;
    translateToggleEl.checked = true;
    targetLangEl.disabled = false;
  }
});

function renderLoopbackOptions() {
  loopbackSelect.innerHTML = '';
  if (sealed) {
    const defOpt = document.createElement('option');
    defOpt.value = '';
    defOpt.textContent = t('lbSystem');
    loopbackSelect.appendChild(defOpt);
    for (let i = 0; i < availableLoopbackDevices.length; i++) {
      const d = availableLoopbackDevices[i];
      if (!d.id) continue;
      const opt = document.createElement('option');
      opt.value = d.id;
      opt.textContent = d.label || `${t('micFallbackPrefix')} ${i + 1}`;
      loopbackSelect.appendChild(opt);
    }
    const desired = prefs.loopbackDevice === 'system' ? '' : (prefs.loopbackDevice || '');
    loopbackSelect.value = desired && [...loopbackSelect.options].some((o) => o.value === desired)
      ? desired
      : '';
    return;
  }
  if (!availableLoopbackDevices.length) {
    const opt = document.createElement('option');
    opt.value = 'system';
    opt.textContent = t('lbSystem');
    loopbackSelect.appendChild(opt);
    return;
  }
  for (const d of availableLoopbackDevices) {
    const opt = document.createElement('option');
    opt.value = d.id;
    opt.textContent = localizeLoopbackLabel(d.id, d.label);
    loopbackSelect.appendChild(opt);
  }
  const desired = prefs.loopbackDevice || 'system';
  loopbackSelect.value = [...loopbackSelect.options].some((o) => o.value === desired)
    ? desired
    : 'system';
}

function applySealedAudioInputs(devices) {
  const list = Array.isArray(devices) ? devices : [];
  availableLoopbackDevices = list;
  availableMics = list;
  renderLoopbackOptions();
  renderMicOptions();
}

if (sealed && typeof sealed.onAudioInputs === 'function') {
  sealed.onAudioInputs(applySealedAudioInputs);
}

// Devices & Models
async function loadLoopbackDevices() {
  if (sealed && typeof sealed.listAudioInputs === 'function') {
    try {
      const devices = await sealed.listAudioInputs();
      applySealedAudioInputs(devices);
    } catch {
      applySealedAudioInputs([]);
    }
    return;
  }
  try {
    const res = await reach('/api/loopback-devices');
    const data = await res.json();
    availableLoopbackDevices = data.devices || [];
    renderLoopbackOptions();
  } catch {
    renderLoopbackOptions();
  }
}

function renderMicOptions(selectedId) {
  const prev = selectedId !== undefined ? selectedId : (prefs.micId || micSelect.value);
  micSelect.innerHTML = '';
  const defOpt = document.createElement('option');
  defOpt.value = '';
  defOpt.textContent = t('defaultMic');
  micSelect.appendChild(defOpt);
  for (let i = 0; i < availableMics.length; i++) {
    const d = availableMics[i];
    if (!d.id) continue;
    const opt = document.createElement('option');
    opt.value = d.id;
    opt.textContent = d.label || `${t('micFallbackPrefix')} ${i + 1}`;
    micSelect.appendChild(opt);
  }
  micSelect.value = prev && [...micSelect.options].some((o) => o.value === prev) ? prev : '';
}

async function loadMics(selectedId) {
  if (sealed && typeof sealed.listAudioInputs === 'function') {
    try {
      const devices = await sealed.listAudioInputs();
      applySealedAudioInputs(devices);
    } catch {
      renderMicOptions(selectedId);
    }
    return;
  }
  if (!navigator.mediaDevices || !navigator.mediaDevices.enumerateDevices) {
    renderMicOptions(selectedId);
    return;
  }
  try {
    const devices = await navigator.mediaDevices.enumerateDevices();
    availableMics = devices
      .filter((d) => d.kind === 'audioinput')
      .map((d) => ({ id: d.deviceId, label: d.label || '' }));
    renderMicOptions(selectedId);
  } catch {
    renderMicOptions(selectedId);
  }
}

async function loadSttModels() {
  try {
    const res = await reach('/api/stt-models');
    const data = await res.json();
    const raw = data.models || [];
    availableSttModels = raw.map((item) =>
      typeof item === 'string'
        ? { id: item, label: item, backend: 'whisper', english_only: item.toLowerCase().includes('distil') || item.toLowerCase().includes('.en') }
        : item,
    );
    renderSttModelOptions();
  } catch {
    renderSttModelOptions();
  }
}

function renderLlmModelOptions() {
  modelSelect.innerHTML = '';
  if (!availableLlmModels.length) {
    const opt = document.createElement('option');
    opt.value = '';
    opt.textContent = t('noLlmModel');
    modelSelect.appendChild(opt);
    return;
  }
  for (const id of availableLlmModels) {
    const opt = document.createElement('option');
    opt.value = id;
    opt.textContent = id;
    modelSelect.appendChild(opt);
  }
  if (prefs.model && availableLlmModels.includes(prefs.model)) {
    modelSelect.value = prefs.model;
  }
}

async function loadModels() {
  try {
    const res = await reach('/api/models');
    const data = await res.json();
    availableLlmModels = data.models || [];
    renderLlmModelOptions();
  } catch {
    renderLlmModelOptions();
  }
}

// Local Audio Meter + WebSocket STT
function startLocalMeter() {
  if (!analyser || !levelFill) return;
  const buf = new Float32Array(analyser.fftSize);
  const tick = () => {
    if (!running || !analyser) return;
    analyser.getFloatTimeDomainData(buf);
    let sum = 0;
    for (let i = 0; i < buf.length; i++) sum += buf[i] * buf[i];
    const rms = Math.sqrt(sum / buf.length);
    const pct = Math.min(100, Math.round(rms * 1400));
    levelFill.style.width = `${pct}%`;
    meterRaf = requestAnimationFrame(tick);
  };
  meterRaf = requestAnimationFrame(tick);
}

async function attachBrowserMic(gen) {
  const Ctx = window.AudioContext || window.webkitAudioContext;
  const ctx = new Ctx();
  audioCtx = ctx;
  if (ctx.state === 'suspended') {
    ctx.resume().catch(() => {});
  }

  const baseAudioConstraints = {
    echoCancellation: true,
    noiseSuppression: true,
    autoGainControl: true,
  };
  const chosenMic = micSelect.value || prefs.micId;
  const audioConstraints = chosenMic
    ? { ...baseAudioConstraints, deviceId: { ideal: chosenMic } }
    : baseAudioConstraints;

  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: audioConstraints });
  } catch (err) {
    if (gen !== sessionGen) {
      ctx.close().catch(() => {});
      return;
    }
    if (chosenMic && (err.name === 'OverconstrainedError' || err.name === 'NotFoundError')) {
      prefs.micId = '';
      savePrefs();
      stream = await navigator.mediaDevices.getUserMedia({ audio: baseAudioConstraints });
    } else {
      throw err;
    }
  }

  if (gen !== sessionGen) {
    stream.getTracks().forEach((tr) => tr.stop());
    ctx.close().catch(() => {});
    return;
  }

  mediaStream = stream;
  const track = mediaStream.getAudioTracks()[0];
  const activeId = track && track.getSettings ? track.getSettings().deviceId : '';
  await loadMics(prefs.micId || activeId);

  if (gen !== sessionGen) return;

  if (ctx.state === 'suspended') {
    await ctx.resume();
  }
  if (gen !== sessionGen) return;

  const source = ctx.createMediaStreamSource(mediaStream);
  analyser = ctx.createAnalyser();
  analyser.fftSize = 1024;
  source.connect(analyser);

  const mute = ctx.createGain();
  mute.gain.value = 0.00001;

  let attached = false;
  if (ctx.audioWorklet) {
    try {
      await ctx.audioWorklet.addModule('/worklet.js');
      if (gen !== sessionGen) return;
      workletNode = new AudioWorkletNode(ctx, 'pcm16-worklet');
      workletNode.port.onmessage = (ev) => {
        if (ws && ws.readyState === WebSocket.OPEN) {
          ws.send(ev.data);
        }
      };
      source.connect(workletNode);
      workletNode.connect(mute);
      mute.connect(ctx.destination);
      attached = true;
    } catch {
      attached = false;
    }
  }

  if (!attached && gen === sessionGen) {
    const processor = ctx.createScriptProcessor(4096, 1, 1);
    const targetRate = 16000;
    const chunkSamples = 1600; // Exact 100ms chunks matching worklet.js & server loopback
    const ratio = ctx.sampleRate / targetRate;
    const chunkBuf = new Int16Array(chunkSamples);
    let offset = 0;
    let srcPos = 0;
    processor.onaudioprocess = (ev) => {
      if (!ws || ws.readyState !== WebSocket.OPEN) return;
      const ch = ev.inputBuffer.getChannelData(0);
      while (srcPos < ch.length) {
        const idx = Math.floor(srcPos);
        const frac = srcPos - idx;
        const s0 = ch[idx];
        const s1 = idx + 1 < ch.length ? ch[idx + 1] : s0;
        const sample = Math.max(-1, Math.min(1, s0 + (s1 - s0) * frac));
        chunkBuf[offset++] = sample < 0 ? sample * 0x8000 : sample * 0x7fff;
        if (offset >= chunkSamples) {
          ws.send(chunkBuf.buffer.slice(0));
          offset = 0;
        }
        srcPos += ratio;
      }
      srcPos -= ch.length;
    };
    source.connect(processor);
    processor.connect(mute);
    mute.connect(ctx.destination);
    workletNode = processor;
  }
}

function int16ToBase64(int16Arr) {
  const bytes = new Uint8Array(int16Arr.buffer, int16Arr.byteOffset, int16Arr.byteLength);
  let bin = '';
  for (let i = 0; i < bytes.length; i += 0x8000) {
    bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(bin);
}

function handleServerEvent(data, gen) {
  if (gen !== sessionGen) return;
  if (data.type === 'ready') {
    if (data.model && [...modelSelect.options].some((o) => o.value === data.model)) {
      if (!modelSelect.value) modelSelect.value = data.model;
    }
    if (data.stt_model && [...sttModelSelect.options].some((o) => o.value === data.stt_model)) {
      if (!sttModelSelect.value) sttModelSelect.value = data.stt_model;
    }
    statusDot.className = 'listening';
    statusText.textContent = data.stt_ready
      ? `${getSourceLabel(prefs.audioSource)} ${t('liveActive')}`
      : t('sttNotReady');
  } else if (data.type === 'level') {
    if (!analyser && levelFill) {
      const pct = Math.min(100, Math.round((data.rms || 0) * 1400));
      levelFill.style.width = `${pct}%`;
    }
  } else if (data.type === 'vad') {
    statusDot.className = data.speaking ? 'speaking' : 'listening';
    statusText.textContent = data.speaking ? t('detecting') : t('liveIdle');
  } else if (data.type === 'subtitle') {
    if (data.seq <= clearedBeforeSeq) return;
    if (data.is_final) {
      let item = finalItems.find((it) => it.gen === gen && it.seq === data.seq);
      if (!item) {
        item = { gen, seq: data.seq, src: data.src || '', dst: '' };
        finalItems.push(item);
        if (finalItems.length > MAX_FINAL_ITEMS) {
          finalItems.shift();
        }
      } else if (data.src) {
        item.src = data.src;
      }
      if (!data.dst_pending && prefs.translateEnabled && data.dst) {
        item.dst = data.dst;
      }
      if (data.seq >= activeSeq) {
        activeSeq = data.seq;
        liveSrc = '';
        liveDst = '';
      }
      renderSubtitles();
    } else if (data.seq >= activeSeq) {
      activeSeq = data.seq;
      if (data.src) liveSrc = data.src;
      if (prefs.translateEnabled && data.dst !== null && data.dst !== undefined) {
        liveDst = data.dst;
      }
      renderSubtitles();
    }
  } else if (data.type === 'error' || data.type === 'warn') {
    const msg = data.message || t('errGeneric');
    statusText.textContent = msg;
    showToast(msg);
  }
}

// ChatQPT와 동일한 클라이언트 VAD + POST /api/stt 업로드 방식 (sealed 마이크 전용 모드)
function createSealedVadUploader(gen) {
  const targetRate = 16000;
  let inSpeech = false;
  let lastVoiceAt = performance.now();
  const preRoll = [];
  let uttChunks = [];
  let uttSamples = 0;

  const flushUtterance = async () => {
    if (gen !== sessionGen) return;
    if (uttSamples < targetRate * 0.35) {
      uttChunks = [];
      uttSamples = 0;
      return;
    }
    const merged = new Int16Array(uttSamples);
    let offset = 0;
    for (const c of uttChunks) {
      merged.set(c, offset);
      offset += c.length;
    }
    uttChunks = [];
    uttSamples = 0;
    statusDot.className = 'listening';
    statusText.textContent = t('liveActive');
    try {
      const cfg = currentConfigPayload();
      const res = await reach('/api/stt', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          pcm_b64: int16ToBase64(merged),
          language: cfg.stt_lang,
          stt_model: cfg.stt_model,
          model: cfg.model,
          target_lang: cfg.target_lang,
          translate_enabled: cfg.translate_enabled,
        }),
      });
      const data = await res.json();
      if (gen !== sessionGen) return;
      if (!res.ok) {
        const msg = (data && data.error) || t('errGeneric');
        statusText.textContent = msg;
        showToast(msg);
        return;
      }
      const src = (data && (data.src || data.text)) || '';
      const dst = (data && data.dst) || '';
      if (src) {
        sealedSeq += 1;
        handleServerEvent({
          type: 'subtitle',
          seq: sealedSeq,
          is_final: true,
          src,
          dst,
          dst_pending: false,
        }, gen);
      }
      if (data && data.warn) showToast(data.warn);
      statusText.textContent = t('liveIdle');
    } catch (err) {
      if (gen !== sessionGen) return;
      const msg = (err && err.message) || t('errGeneric');
      statusText.textContent = msg;
      showToast(msg);
    }
  };

  return (int16Chunk, rms) => {
    if (!running || gen !== sessionGen) return;
    if (levelFill) {
      const pct = Math.min(100, Math.round((rms || 0) * 1400));
      levelFill.style.width = `${pct}%`;
    }
    const nowMs = performance.now();
    if (rms >= 0.012) {
      if (!inSpeech) {
        inSpeech = true;
        statusDot.className = 'speaking';
        statusText.textContent = t('detecting');
        for (const prev of preRoll) {
          uttChunks.push(prev);
          uttSamples += prev.length;
        }
        preRoll.length = 0;
      }
      lastVoiceAt = nowMs;
      uttChunks.push(int16Chunk);
      uttSamples += int16Chunk.length;
    } else if (inSpeech) {
      uttChunks.push(int16Chunk);
      uttSamples += int16Chunk.length;
      if (nowMs - lastVoiceAt >= 700 || uttSamples >= targetRate * 25) {
        inSpeech = false;
        statusDot.className = 'listening';
        flushUtterance();
      }
    } else {
      preRoll.push(int16Chunk);
      if (preRoll.length > 3) preRoll.shift();
    }
  };
}

async function startSealed(gen) {
  const srcMode = prefs.audioSource || 'mic';
  if (typeof sealed.micStart !== 'function') {
    throw new Error(t('errGeneric'));
  }

  // iPad/iPhone 클라이언트 오디오 입력 전용: ChatQPT와 완전히 동일한 sealed.micStart + VAD + POST /api/stt 방식
  const lbId = loopbackSelect.value || (prefs.loopbackDevice === 'system' ? '' : (prefs.loopbackDevice || ''));
  const micId = micSelect.value || prefs.micId || '';
  const micOpts = srcMode === 'loopback'
    ? { deviceId: lbId, raw: true }
    : srcMode === 'both'
      ? { deviceId: lbId || micId, extraDeviceId: micId && micId !== lbId ? micId : '', raw: false }
      : { deviceId: micId, raw: false };

  starting = false;
  running = true;
  statusDot.className = 'listening';
  statusText.textContent = `${getSourceLabel(srcMode)} ${t('liveActive')}`;
  micBtn.textContent = t('liveStop');
  micBtn.classList.add('active');
  const pushChunk = createSealedVadUploader(gen);
  sealed.micStart(pushChunk, (msg) => {
    if (gen !== sessionGen) return;
    stop({ preserveStatus: true });
    statusText.textContent = msg || t('errGeneric');
    showToast(msg || t('errGeneric'));
  }, micOpts);
}

async function start() {
  if (starting || running) return;
  starting = true;
  const gen = ++sessionGen;
  activeSeq = 0;
  clearedBeforeSeq = 0;
  sealedSeq = 0;

  try {
    statusText.textContent = t('connecting');
    if (sealed) {
      await startSealed(gen);
      return;
    }
    const srcMode = prefs.audioSource || 'loopback';

    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    const socket = new WebSocket(`${proto}//${location.host}/api/ws`);
    socket.binaryType = 'arraybuffer';
    ws = socket;

    socket.onopen = () => {
      if (ws !== socket) return;
      pushConfig();
    };

    socket.onmessage = (ev) => {
      if (ws !== socket) return;
      let data;
      try {
        data = JSON.parse(ev.data);
      } catch {
        return;
      }
      handleServerEvent(data, gen);
    };

    socket.onclose = () => {
      if (ws !== socket) return;
      if (running || starting) stop();
    };

    if (srcMode === 'mic' || srcMode === 'both') {
      await attachBrowserMic(gen);
    }

    if (gen !== sessionGen || ws !== socket) {
      return;
    }
    if (socket.readyState === WebSocket.CLOSED || socket.readyState === WebSocket.CLOSING) {
      stop();
      return;
    }

    starting = false;
    running = true;
    if (analyser) startLocalMeter();
    micBtn.textContent = t('liveStop');
    micBtn.classList.add('active');
  } catch (err) {
    if (gen !== sessionGen) return;
    starting = false;
    const msg = (err && err.message) || t('errGeneric');
    stop({ preserveStatus: true });
    statusText.textContent = msg;
    showToast(msg);
  }
}

function stop(opts = {}) {
  sessionGen += 1;
  starting = false;
  running = false;
  activeSeq = 0;
  clearedBeforeSeq = 0;
  if (meterRaf) {
    cancelAnimationFrame(meterRaf);
    meterRaf = 0;
  }
  analyser = null;
  micBtn.textContent = t('liveStart');
  micBtn.classList.remove('active');
  statusDot.className = '';
  if (!opts.preserveStatus) {
    statusText.textContent = t('idle');
  }
  if (levelFill) levelFill.style.width = '0%';

  if (sealed && typeof sealed.micStop === 'function') {
    sealed.micStop();
  }
  if (sealedPcmTimer) {
    clearInterval(sealedPcmTimer);
    sealedPcmTimer = 0;
  }
  sealedPcmQueue = [];
  if (sealedAbort) {
    sealedAbort.abort();
    sealedAbort = null;
  }
  if (sealedLiveId) {
    const oldId = sealedLiveId;
    sealedLiveId = null;
    reach(`/api/live/${oldId}/stop`, { method: 'POST' }).catch(() => {});
  }
  if (workletNode) {
    workletNode.disconnect();
    workletNode.onaudioprocess = null;
    workletNode = null;
  }
  if (mediaStream) {
    mediaStream.getTracks().forEach((tr) => tr.stop());
    mediaStream = null;
  }
  if (audioCtx) {
    audioCtx.close().catch(() => {});
    audioCtx = null;
  }
  if (ws) {
    const oldWs = ws;
    ws = null;
    oldWs.onopen = null;
    oldWs.onmessage = null;
    oldWs.onclose = null;
    if (oldWs.readyState === WebSocket.OPEN || oldWs.readyState === WebSocket.CONNECTING) {
      oldWs.close();
    }
  }
}

function setAudioSource(mode) {
  prefs.audioSource = mode || 'loopback';
  audioSourceEl.value = prefs.audioSource;
  audioSourceOpt.value = prefs.audioSource;
  savePrefs();
  syncHudSelectButtons();
  showToast(`${t('toastSource')}: ${getSourceLabel(prefs.audioSource)}`);
  if (running) {
    stop();
    start();
  }
}

function selectMic(deviceId) {
  prefs.micId = deviceId || '';
  if ([...micSelect.options].some((o) => o.value === prefs.micId)) {
    micSelect.value = prefs.micId;
  }
  savePrefs();
  if (running && (prefs.audioSource === 'mic' || prefs.audioSource === 'both')) {
    stop();
    start();
  } else {
    loadMics(prefs.micId);
  }
}

// Event Bindings
micBtn.addEventListener('click', () => {
  if (running) stop();
  else start();
});

clearBtn.addEventListener('click', clearSubtitles);

if (uiLangSelect) {
  uiLangSelect.addEventListener('change', () => {
    prefs.uiLang = uiLangSelect.value || 'system';
    savePrefs();
    applyThemeAndControls();
    const resolved = resolveUiLang();
    showToast(`${t('toastUiLang')}: ${NATIVE_LANG_NAMES[resolved] || resolved}`);
  });
}

audioSourceEl.addEventListener('change', () => setAudioSource(audioSourceEl.value));
audioSourceOpt.addEventListener('change', () => setAudioSource(audioSourceOpt.value));

loopbackSelect.addEventListener('change', () => {
  prefs.loopbackDevice = loopbackSelect.value || (sealed ? '' : 'system');
  savePrefs();
  if (sealed && running && (prefs.audioSource === 'loopback' || prefs.audioSource === 'both')) {
    stop();
    start();
  } else {
    pushConfig();
  }
  const label = loopbackSelect.options[loopbackSelect.selectedIndex]?.textContent || prefs.loopbackDevice;
  showToast(`${t('toastLoopback')}: ${label}`);
});

sttLangEl.addEventListener('change', () => {
  prefs.sttLang = sttLangEl.value;
  savePrefs();
  syncHudSelectButtons();
  renderSttModelOptions();
  pushConfig();
});

translateToggleEl.addEventListener('change', () => {
  toggleTranslate(translateToggleEl.checked);
});

targetLangEl.addEventListener('change', () => {
  prefs.targetLang = targetLangEl.value;
  if (!prefs.translateEnabled) {
    prefs.translateEnabled = true;
    translateToggleEl.checked = true;
    targetLangEl.disabled = false;
  }
  savePrefs();
  syncHudSelectButtons();
  pushConfig();
  showToast(`${t('toastTarget')}: ${getTargetLabel(prefs.targetLang)}`);
});

micSelect.addEventListener('change', () => selectMic(micSelect.value));

sttModelSelect.addEventListener('change', () => {
  prefs.sttModel = sttModelSelect.value || 'auto';
  savePrefs();
  renderSttModelOptions();
  pushConfig();
});

modelSelect.addEventListener('change', () => {
  prefs.model = modelSelect.value;
  savePrefs();
  pushConfig();
});

settingsBtn.addEventListener('click', () => {
  const opening = settingsDrawer.hidden;
  setSettingsOpen(opening);
  if (opening && sealed && typeof sealed.listAudioInputs === 'function') {
    loadLoopbackDevices();
  }
});
closeSettingsBtn.addEventListener('click', () => setSettingsOpen(false));

editLayoutBtn.addEventListener('click', () => setEditMode(!editingLayout));
drawerEditLayoutBtn.addEventListener('click', () => setEditMode(true));
doneEditBtn.addEventListener('click', () => setEditMode(false));

document.querySelectorAll('.pos-preset').forEach((btn) => {
  btn.addEventListener('click', () => applyPositionPreset(btn.dataset.pos));
});

const resetBoxes = () => applyPositionPreset('bottom');
resetLayoutBtn.addEventListener('click', resetBoxes);
resetLayoutInlineBtn.addEventListener('click', resetBoxes);

resetShortcutsBtn.addEventListener('click', () => {
  cancelShortcutRecording();
  prefs.shortcuts = structuredClone(DEFAULT_PREFS.shortcuts);
  savePrefs();
  renderShortcutInputs();
});

resetAllBtn.addEventListener('click', () => {
  cancelShortcutRecording();
  const prevSource = prefs.audioSource;
  prefs = structuredClone(DEFAULT_PREFS);
  savePrefs();
  applyThemeAndControls();
  if (running && prevSource !== prefs.audioSource) {
    stop();
    start();
  } else {
    pushConfig();
  }
});

bgColorEl.addEventListener('input', () => {
  prefs.bgColor = bgColorEl.value;
  savePrefs();
  applyThemeAndControls();
});

captionOpacityEl.addEventListener('input', () => {
  prefs.captionOpacity = Number(captionOpacityEl.value);
  savePrefs();
  applyThemeAndControls();
});

document.querySelectorAll('.bg-preset').forEach((btn) => {
  btn.addEventListener('click', () => {
    prefs.bgColor = btn.dataset.color;
    savePrefs();
    applyThemeAndControls();
  });
});

srcFontEl.addEventListener('change', () => {
  prefs.srcFont = srcFontEl.value;
  savePrefs();
  applyThemeAndControls();
});
srcSizeEl.addEventListener('input', () => {
  prefs.srcSize = Number(srcSizeEl.value);
  savePrefs();
  applyThemeAndControls();
});
srcColorEl.addEventListener('input', () => {
  prefs.srcColor = srcColorEl.value;
  savePrefs();
  applyThemeAndControls();
});
srcMaxLinesEl.addEventListener('input', () => {
  prefs.srcMaxLines = Number(srcMaxLinesEl.value);
  savePrefs();
  applyThemeAndControls();
});

dstFontEl.addEventListener('change', () => {
  prefs.dstFont = dstFontEl.value;
  savePrefs();
  applyThemeAndControls();
});
dstSizeEl.addEventListener('input', () => {
  prefs.dstSize = Number(dstSizeEl.value);
  savePrefs();
  applyThemeAndControls();
});
dstColorEl.addEventListener('input', () => {
  prefs.dstColor = dstColorEl.value;
  savePrefs();
  applyThemeAndControls();
});
dstMaxLinesEl.addEventListener('input', () => {
  prefs.dstMaxLines = Number(dstMaxLinesEl.value);
  savePrefs();
  applyThemeAndControls();
});

// Init
applyThemeAndControls();
Promise.all([loadLoopbackDevices(), loadMics(), loadSttModels(), loadModels()]);
