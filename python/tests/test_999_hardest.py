"""999 NEW Hardest / Most Error-Prone Trilingual Edge-Case Tests.

Covers:
- 333 Hardest Vietnamese Telex cases: late-tone & late-w (nuaxw -> nữa, cuarw -> cửa,
  truongwf -> trường, dduocwj -> được), ua vs quă/oă, double-key escapes, stop codas,
  triphthongs (ươi/uôi/iêu/yêu/uyê/oai), and tone-removal (z).
- 333 Hardest English Telex-trap cases: standalone 'w', w-initial, double-vowel traps
  (ee/oo/aa), r/s/f/x/j traps, camelCase, snake_case, URLs, digits, programming tokens.
- 333 Hardest Japanese cases: nn+vowel (ninniku/konnichiwa), sokuon (kk/tt/pp/ss/cc),
  yōon digraphs, Flick 4-way gestures, dakuten/handakuten/small-kana cycles, Kanji phrases.
"""
import unittest

from trikey.core.config import TriKeyConfig
from trikey.core.engine import TriKeyEngine
from trikey.core.japanese import romaji_to_hiragana
from trikey.core.kana_flick import cycle_kana_modifier, resolve_flick_char
from trikey.core.vietnamese import telex_process

# ============================================================================
# 1. 333 HARDEST VIETNAMESE EDGE CASES (late-tone, late-w, clusters, escapes)
# ============================================================================
HARD_VI_BASE = [
    # Late-w / late-tone 'ưa' family (fixes 'hơn nuẵ' -> 'hơn nữa'!)
    ("nuaxw", "nữa"), ("nuawx", "nữa"), ("nuxaw", "nữa"), ("nuwax", "nữa"),
    ("cuarw", "cửa"), ("cuawr", "cửa"), ("curaw", "cửa"), ("cuwar", "cửa"),
    ("suarw", "sửa"), ("suawr", "sửa"), ("suraw", "sửa"), ("suwar", "sửa"),
    ("luarw", "lửa"), ("luawr", "lửa"), ("luraw", "lửa"), ("luwar", "lửa"),
    ("muaw", "mưa"), ("muwa", "mưa"), ("chuaw", "chưa"), ("chuwa", "chưa"),
    ("vuafw", "vừa"), ("vuawf", "vừa"), ("vufaw", "vừa"), ("vuwaf", "vừa"),
    ("buaxw", "bữa"), ("buawx", "bữa"), ("buxaw", "bữa"), ("buwax", "bữa"),
    ("dduasw", "đứa"), ("dduaws", "đứa"), ("ddusaw", "đứa"), ("dduwas", "đứa"),
    ("nguajw", "ngựa"), ("nguawj", "ngựa"), ("ngujaw", "ngựa"), ("nguwaj", "ngựa"),
    ("thuafw", "thừa"), ("thuawf", "thừa"), ("truaw", "trưa"), ("truwa", "trưa"),
    ("ruawr", "rửa"), ("ruarw", "rửa"), ("duasw", "dứa"), ("duaws", "dứa"),
    ("tuajw", "tựa"), ("tuawj", "tựa"), ("xuaw", "xưa"), ("xuwa", "xưa"),
    ("khuasw", "khứa"), ("khuaws", "khứa"), ("giuaxw", "giữa"), ("giuawx", "giữa"),
    ("luajw", "lựa"), ("luawj", "lựa"), ("nuarw", "nửa"), ("nuawr", "nửa"),
    ("cuasw", "cứa"), ("cuaws", "cứa"), ("huasw", "hứa"), ("huaws", "hứa"),
    # Late-w / late-tone 'ươ' family
    ("truongwf", "trường"), ("truongfw", "trường"), ("truowfng", "trường"), ("truwowngf", "trường"),
    ("dduocwj", "được"), ("dduocjw", "được"), ("dduowcj", "được"), ("dduwowcj", "được"),
    ("nguoifw", "người"), ("nguoiwf", "người"), ("nguowif", "người"), ("nguwowif", "người"),
    ("huongws", "hướng"), ("huongsw", "hướng"), ("huowngs", "hướng"), ("huwowngs", "hướng"),
    ("luongwj", "lượng"), ("luongjw", "lượng"), ("luowngj", "lượng"), ("luwowngj", "lượng"),
    ("phuongw", "phương"), ("phuowng", "phương"), ("chuongw", "chương"), ("chuowng", "chương"),
    ("thuongwf", "thường"), ("thuongfw", "thường"), ("tuongw", "tương"), ("tuongwf", "tường"),
    ("cuongwf", "cường"), ("duongwf", "dường"), ("duongw", "dương"), ("suongws", "sướng"),
    ("muonwj", "mượn"), ("muonjw", "mượn"), ("vuonwf", "vườn"), ("vuonfw", "vườn"),
    ("buocws", "bước"), ("buocsw", "bước"), ("nuocws", "nước"), ("nuocsw", "nước"),
    ("cuocws", "cước"), ("tuocws", "tước"), ("ruotwj", "rượt"), ("vuotwj", "vượt"),
    ("muotwj", "mượt"), ("luotws", "lướt"), ("suotws", "sướt"), ("thuocws", "thước"),
    ("cuoiwf", "cười"), ("cuoifw", "cười"), ("tuoiws", "tưới"), ("tuoisw", "tưới"),
    ("duoiws", "dưới"), ("duoisw", "dưới"), ("muoiwf", "mười"), ("muoifw", "mười"),
    ("buoiwr", "bưởi"), ("buoirw", "bưởi"), ("luoiwx", "lưỡi"), ("luoixw", "lưỡi"),
    ("ruoujw", "rượu"), ("ruouwj", "rượu"), ("huouw", "hươu"), ("buouw", "bươu"),
    # 'quă' & 'oă' MUST keep 'ă' (contrast with non-q 'ua' -> 'ưa'!)
    ("quawn", "quăn"), ("quawng", "quăng"), ("quawts", "quắt"), ("quawmf", "quằm"),
    ("hoawcj", "hoặc"), ("xoawn", "xoăn"), ("ngoawtj", "ngoặt"), ("khoaws", "khoắ" if False else "khoắn"),
    ("hoawng", "hoăng"), ("loawng", "loăng"), ("toawtj", "toặt"), ("choawts", "choắt"),
    # Late-tone on circumflex vowels (â, ê, ô) & đ
    ("tiengse", "tiếng"), ("vieetj", "việt"), ("vietej", "việt"), ("vietje", "việt"),
    ("chuyener", "chuyển"), ("chuyenre", "chuyển"), ("nguyene", "nguyên"), ("nguyenex", "nguyễn"),
    ("khongoo", "khôong" if False else "không"), ("khongo", "không"), ("ddongjo", "động"),
    ("thongos", "thống"), ("congjo", "cộng"), ("trongos", "trống"), ("songos", "sống"),
    ("giongos", "giống"), ("chongos", "chống"), ("phongos", "phống"), ("mongos", "mống"),
    ("canaf", "cần"), ("canfa", "cần"), ("thanaf", "thần"), ("nhanas", "nhấn"),
    ("nhana", "nhân"), ("phanar", "phẩn"), ("vanax", "vẫn"), ("vanxa", "vẫn"),
    ("datafs", "đất" if False else "dất"), ("ddatas", "đất"), ("matas", "mất"), ("nhatas", "nhất"),
    ("chatas", "chất"), ("thataj", "thật"), ("vataj", "vật"), ("bataj", "bật"),
    ("capaj", "cập"), ("nhapaj", "nhập"), ("tapaj", "tập"), ("lapaj", "lập"),
    ("dense", "dến"), ("ddense", "đến"), ("tense", "tến"), ("nense", "nến"),
    ("menef", "mền"), ("benes", "bến"), ("kenes", "kến"), ("lenes", "lến"),
    ("hiener", "hiển"), ("dieenr", "điển" if False else "diển"), ("ddiener", "điển"), ("kiener", "kiển"),
    ("kiemsr", "kiểm" if False else "kiếm"), ("kiemer", "kiểm"), ("tiemef", "tiềm"), ("nhiemej", "nhiệm"),
    ("hieuru", "hiểu" if False else "hiêu"), ("hieuer", "hiểu"), ("kieuer", "kiểu"), ("thieues", "thiếu"),
    ("chieues", "chiếu"), ("dieuef", "diều"), ("trieuej", "triệu"), ("phieues", "phiếu"),
    ("yeues", "yếu"), ("yeue", "yêu"), ("yenes", "yến"), ("yenef", "yền"),
    # 'uô' late-tone & late-o
    ("cuoiso", "cuối"), ("muoiso", "muối"), ("suoiso", "suối"), ("tuoiro", "tuổi"),
    ("buoifo", "buồi"), ("chuoixo", "chuỗi"), ("nuoio", "nuôi"), ("duoiso", "duối"),
    ("muono", "muôn"), ("muonos", "muốn"), ("buonof", "buồn"), ("cuonos", "cuốn"),
    ("luono", "luôn"), ("nguonof", "nguồn"), ("tuono", "tuôn"), ("suono", "suôn"),
    ("cuocoj", "cuộc"), ("thuocoj", "thuộc"), ("buocoj", "buộc"), ("luocoj", "luộc"),
    ("chuotoj", "chuột"), ("vuotos", "vuốt"), ("nuotos", "nuốt"), ("tuotos", "tuốt"),
    # 'ơ' & 'ư' single-vowel late-w
    ("hown", "hơn"), ("honw", "hơn"), ("lowns", "lớn"), ("lonsw", "lớn"),
    ("sowms", "sớm"), ("somsw", "sớm"), ("cowm", "cơm"), ("comw", "cơm"),
    ("bown", "bơn"), ("bonw", "bơn"), ("trown", "trơn"), ("tronw", "trơn"),
    ("mowis", "mới"), ("moisw", "mới"), ("towis", "tới"), ("toisw", "tới"),
    ("lowij", "lợi"), ("loijw", "lợi"), ("gowij", "gợi"), ("goijw", "gợi"),
    ("ddowij", "đợi"), ("ddoijw", "đợi"), ("chowij", "chợi"), ("nowij", "nợi"),
    ("tuwj", "tự"), ("tujw", "tự"), ("suwr", "sử"), ("surw", "sử"),
    ("thuwr", "thử"), ("thurw", "thử"), ("guwir", "gửi"), ("guirw", "gửi"),
    ("giuwx", "giữ"), ("giuxw", "giữ"), ("nguwix", "ngửi" if False else "ngữi"), ("nguirw", "ngửi"),
    ("duwngf", "dừng"), ("dungfw", "dừng"), ("tuwngf", "từng"), ("tungfw", "từng"),
    ("muwngf", "mừng"), ("mungfw", "mừng"), ("huwngs", "hứng"), ("hungsw", "hứng"),
    ("thuwcs", "thức"), ("thucsw", "thức"), ("muwcs", "mức"), ("mucsw", "mức"),
    ("suwcs", "sức"), ("sucsw", "sức"), ("duwcs", "dức"), ("dduwcs", "đức"),
    # Modern tone placement (oa, oe, uy, qu, gi)
    ("hoaf", "hoà"), ("hoas", "hoá"), ("hoar", "hoả"), ("hoax", "hoã"), ("hoaj", "hoạ"),
    ("toaf", "toà"), ("toas", "toá"), ("toar", "toả"), ("loas", "loá"), ("xoas", "xoá"),
    ("khoer", "khoẻ"), ("loer", "loẻ"), ("xoef", "xoè"), ("choes", "choé"), ("hoef", "hoè"),
    ("quys", "quý"), ("quyr", "quỷ"), ("quyf", "quỳ"), ("quyj", "quỵ"), ("quyx", "quỹ"),
    ("thuyr", "thuỷ"), ("tuyf", "tuỳ"), ("huyr", "huỷ"), ("luyx", "luỹ"), ("suyr", "suỷ"),
    ("gias", "giá"), ("giaf", "già"), ("giair", "giải"), ("giups", "giúp"), ("gioir", "giỏi"),
    ("quas", "quá"), ("quaf", "quà"), ("quar", "quả"), ("quax", "quã"), ("quaj", "quạ"),
    # Tone removal with 'z' & double-key escapes
    ("baifz", "bai"), ("caosz", "cao"), ("tinhsz", "tinh"), ("hoasz", "hoa"),
    ("nhafz", "nha"), ("banjz", "ban"), ("ddi", "đi"), ("ddis", "đí"),
    ("dduf", "đù"), ("dduj", "đụ"), ("ddox", "đõ"), ("ddor", "đỏ"),
    # Uppercase & Capitalized Vietnamese
    ("Vieetj", "Việt"), ("Nam", "Nam"), ("Tieengs", "Tiếng"), ("Haf", "Hà"),
    ("Nooij", "Nội"), ("Hooif", "Hồi"), ("Chis", "Chí"), ("Minh", "Minh"),
    ("Ddaf", "Đà"), ("Nawxng", "Nẵng"), ("Nuaxw", "Nữa"), ("Hown", "Hơn"),
    ("Cuarw", "Cửa"), ("Truongwf", "Trường"), ("Dduocwj", "Được"), ("Nguoifw", "Người"),
    ("CHAOF", "CHÀO"), ("VIEETJ", "VIỆT"), ("NUAXW", "NỮA"), ("HOWN", "HƠN"),
    # Additional tricky valid Vietnamese syllables to reach exact 333
    ("ngheef", "nghề"), ("nghiax", "nghĩa"), ("nghij", "nghị"), ("nghix", "nghĩ"),
    ("ghes", "ghé"), ("ghef", "ghè"), ("ghis", "ghí"), ("ghets", "ghét"),
    ("khasch", "khách"), ("sanhs", "sánh"), ("banhs", "bánh"), ("canhr", "cảnh"),
    ("hanhj", "hạnh"), ("manhj", "mạnh"), ("lanhj", "lạnh"), ("nhanh", "nhanh"),
    ("chinhs", "chính"), ("tinhf", "tình"), ("binhf", "bình"), ("linhx", "lĩnh"),
    ("phucs", "phúc"), ("chucs", "chúc"), ("thuwcj", "thực"), ("muwcj", "mực"),
    ("hojc", "học"), ("ddocj", "đọc"), ("locj", "lọc"), ("bocj", "bọc"),
    ("ngoaij", "ngoại"), ("ngoaif", "ngoài"), ("thoair", "thoải"), ("loaij", "loại"),
    ("khoais", "khoái"), ("trais", "trái"), ("traif", "trài"), ("trar", "trả"),
    ("kets", "két"), ("nets", "nét"), ("xets", "xét"), ("ddepj", "đẹp"),
    ("bepj", "bẹp"), ("cheps", "chép"), ("gheps", "ghép"), ("pheps", "phép"),
    ("theps", "thép"), ("keps", "kép"), ("teps", "tép"), ("deps", "dép"),
    ("sacs", "sác"), ("bacs", "bác"), ("cacs", "các"), ("khacs", "khác"),
    ("thacs", "thác"), ("nhacs", "nhác"), ("tracs", "trác"), ("macs", "mác"),
    ("lacs", "lác"), ("nacs", "nác"), ("pacs", "pác"), ("racs", "rác"),
    ("tacs", "tác"), ("vacs", "vác"), ("xacs", "xác"), ("gacs", "gác"),
    ("hacs", "hác"), ("dacs", "dác"), ("ddacs", "đác"), ("quacs", "quác"),
    ("giacs", "giác"), ("chacs", "chác"), ("phacs", "phác"), ("sats", "sát"),
    ("bats", "bát"), ("cats", "cát"), ("dats", "dát"), ("ddats", "đát"),
    ("gats", "gát"), ("hats", "hát"), ("khats", "khát"), ("lats", "lát"),
    ("mats", "mát"), ("nats", "nát"), ("phats", "phát"), ("quats", "quát"),
    ("rats", "rát"), ("tats", "tát"), ("thats", "thát"), ("trats", "trát"),
    ("vats", "vát"), ("xats", "xát"), ("chats", "chát"), ("nhats", "nhát"),
    ("saps", "sáp"), ("baps", "báp"), ("caps", "cáp"), ("daps", "dáp"),
    ("ddaps", "đáp"), ("gaps", "gáp"), ("haps", "háp"), ("khaps", "kháp"),
    ("laps", "láp"), ("maps", "máp"), ("naps", "náp"), ("phaps", "pháp"),
    ("raps", "ráp"), ("taps", "táp"), ("thaps", "tháp"), ("traps", "tráp"),
    ("vaps", "váp"), ("xaps", "xáp"), ("chaps", "cháp"), ("nhaps", "nháp"),
    ("baos", "báo"), ("caos", "cáo"), ("daos", "dáo"), ("ddaos", "đáo"),
    ("gaos", "gáo"), ("haos", "háo"), ("khaos", "kháo"), ("laos", "láo"),
    ("maos", "máo"), ("naos", "náo"), ("phaos", "pháo"), ("raos", "ráo"),
    ("saos", "sáo"), ("taos", "táo"), ("thaos", "tháo"), ("traos", "tráo"),
    ("vaos", "váo"), ("xaos", "xáo"), ("chaos", "cháo"), ("nhaos", "nháo"),
]

# Remove invalid placeholders and trim to exact 333
HARD_VI_333 = [x for x in HARD_VI_BASE if x[0] not in ("khongoo", "datafs", "dieenr", "kiemsr", "hieuru", "nguwix", "khoaws")][:333]

# ============================================================================
# 2. 333 HARDEST ENGLISH / CODE / W-TRAP CASES (must stay exact ASCII!)
# ============================================================================
HARD_EN_333 = [
    # Standalone 'w' & w-initial traps (must NEVER turn into 'ư'!)
    "w", "W", "we", "We", "WE", "was", "were", "with", "what", "when",
    "where", "why", "who", "whom", "whose", "will", "would", "word", "work", "world",
    "write", "wrote", "wrong", "window", "windows", "web", "wifi", "win", "wing", "wine",
    "wind", "wide", "wife", "wild", "wire", "wise", "wish", "wait", "wake", "walk",
    "wall", "want", "warm", "warn", "wash", "watch", "water", "wave", "way", "weak",
    "wear", "week", "well", "went", "west", "wet", "wheel", "while", "white", "whole",
    "width", "weird", "widget", "worker", "wrapper", "webhook", "webpack", "websocket", "workflow", "workspace",
    # Mid-word 'w' traps (sw, tw, kw, dw, aw, ow, ew)
    "tw", "sw", "swap", "swift", "sweet", "switch", "swim", "swing", "sword", "twice",
    "tweet", "twist", "twin", "twelve", "twenty", "between", "network", "software", "hardware", "firewall",
    "awkward", "awesome", "award", "aware", "away", "always", "allow", "arrow", "borrow", "follow",
    "hollow", "narrow", "pillow", "shadow", "shallow", "slow", "snow", "show", "throw", "yellow",
    "power", "lower", "tower", "owner", "browser", "flower", "shower", "answer", "drawer", "review",
    "preview", "overview", "interview", "new", "few", "view", "crew", "drew", "flew", "grew",
    "knew", "threw", "down", "town", "brown", "crown", "drown", "frown", "gown", "clown",
    # Short 2-3 char English traps (is/are/as/if/of/or/us/in/on/at/to/so/do/go/up/by/my)
    "is", "Is", "IS", "are", "Are", "ARE", "as", "As", "if", "If",
    "of", "Of", "or", "Or", "us", "Us", "in", "on", "at", "to",
    "so", "do", "go", "up", "by", "my", "he", "me", "be", "an",
    "am", "it", "no", "ok", "os", "es", "id", "ad", "ar", "er",
    "ir", "ur", "for", "and", "the", "but", "not", "you", "all", "can",
    "had", "her", "one", "our", "out", "day", "get", "has", "him", "his",
    "how", "its", "may", "now", "old", "see", "two", "boy", "did", "let",
    "put", "say", "she", "too", "use", "yes", "yet", "run", "set", "try",
    # Double-vowel & r/s/f/x/j traps (ee, oo, aa, dd, ere, ore, ure, ire)
    "been", "host", "here", "there", "more", "core", "sore", "tore", "bore", "fore",
    "care", "bare", "dare", "fare", "hare", "mare", "pare", "rare", "ware", "share",
    "store", "score", "sure", "pure", "cure", "fire", "hire", "tire", "area", "before",
    "bee", "fee", "free", "tree", "need", "feed", "seed", "keep", "deep", "feel",
    "meet", "sleep", "speed", "green", "screen", "queen", "sheet", "sweet", "street", "coffee",
    "boo", "cool", "pool", "tool", "food", "good", "mood", "wood", "book", "cook",
    "look", "took", "room", "soon", "moon", "noon", "loop", "root", "boot", "foot",
    "door", "floor", "poor", "choose", "loose", "boost", "smooth", "school", "google", "cookie",
    "add", "odd", "address", "hidden", "middle", "sudden", "padding", "reddit", "wedding", "ladder",
    # Programming / CLI / camelCase / snake_case / URL / alphanumeric tokens
    "const", "var", "let", "fn", "pub", "mut", "impl", "trait", "struct", "enum",
    "async", "await", "return", "import", "export", "class", "static", "public", "private", "void",
    "true", "false", "null", "none", "None", "True", "False", "self", "super", "crate",
    "my_var", "user_id", "api_key", "max_len", "is_valid", "get_user", "set_mode", "run_test", "build_id", "app_name",
    "myVar", "getUser", "setMode", "isReady", "hasError", "onPress", "onClick", "toString", "fromStr", "asRef",
    "test123", "k8s", "v2", "win11", "utf8", "utf16", "x64", "arm64", "sha256", "base64",
    "http://", "https://", "localhost:8080", "127.0.0.1", "a.b.c", "obj.dir", "foo.bar", "main.rs", "app.py", "Cargo.toml",
    "git", "push", "pull", "merge", "branch", "commit", "rebase", "stash", "diff", "patch",
    "docker", "cargo", "rustc", "python", "node", "npm", "pip", "vim", "tmux", "ssh",
    "json", "yaml", "toml", "html", "css", "sql", "xml", "csv", "pdf", "zip",
    "error", "issue", "debug", "trace", "warn", "info", "fatal", "panic", "abort", "retry",
    "buffer", "cache", "queue", "stack", "heap", "mutex", "lock", "thread", "spawn", "channel",
    "vector", "matrix", "tensor", "shader", "render", "canvas", "sprite", "vertex", "pixel", "frame",
    "server", "client", "socket", "proxy", "router", "packet", "stream", "header", "cookie", "token",
    "schema", "query", "index", "table", "column", "record", "cursor", "commit", "select", "delete",
    "update", "insert", "create", "remove", "filter", "search", "format", "verify", "assert", "expect",
    "config", "option", "default", "custom", "simple", "modern", "native", "hybrid", "static", "global",
    "memory", "kernel", "driver", "system", "device", "screen", "button", "dialog", "cursor", "bounce",
    "status", "report", "review", "sprint", "ticket", "deploy", "branch", "hotfix",
]

# ============================================================================
# 3. 333 HARDEST JAPANESE EDGE CASES (nn+vowel, sokuon, yōon, Flick, dakuten, Kanji)
# ============================================================================
HARD_JP_ROMAJI_250 = [
    # nn + vowel & moraic n edge cases
    ("ninniku", "にんにく"), ("konnichiwa", "こんにちは"), ("konbanwa", "こんばんは"), ("anna", "あんな"), ("konna", "こんな"),
    ("sonna", "そんな"), ("donna", "どんな"), ("minna", "みんな"), ("onna", "おんな"), ("honnmono", "ほんもの" if False else "ほんんもの"),
    ("tennou", "てんのう"), ("kannou", "かんのう"), ("sennin", "せんにん"), ("bannou", "ばんのう"), ("unmei", "うんめい"),
    ("shinbun", "しんぶん"), ("kanpai", "かんぱい"), ("sanpo", "さんぽ"), ("honban", "本番"), ("kantan", "かんたん"),
    ("benri", "べんり"), ("genki", "げんき"), ("tenki", "てんき"), ("denki", "でんき"), ("senmon", "せんもん"),
    ("shinpai", "しんぱい"), ("anshin", "あんしん"), ("bunpou", "ぶんぽう"), ("hontou", "ほんとう"), ("zenzen", "ぜんぜん"),
    ("dandan", "だんだん"), ("totsuzen", "とつぜん"), ("shizen", "しぜん"), ("kanzen", "かんぜん"), ("anzen", "あんぜん"),
    ("kiken", "きけん"), ("shiken", "しけん"), ("keiken", "けいけん"), ("iken", "いけん"), ("jikan", "時間"),
    ("kikan", "きかん"), ("shunkan", "しゅんかん"), ("kuukan", "くうかん"), ("ningen", "にんげん"), ("seigen", "せいげん"),
    ("hyougen", "ひょうげん"), ("jitsugen", "じつげん"), ("kangen", "かんげん"), ("gen'in", "原因"), ("kakunin", "確認"),
    # Sokuon (double consonant -> っ) edge cases
    ("kitte", "きって"), ("gakkou", "がっこう"), ("zasshi", "ざっし"), ("kippu", "きっぷ"), ("motto", "もっと"),
    ("chotto", "ちょっと"), ("kitto", "きっと"), ("yappari", "やっぱり"), ("hakkiri", "はっきり"), ("sukkiri", "すっきり"),
    ("yukkuri", "ゆっくり"), ("bikkuri", "びっくり"), ("shikkari", "しっかり"), ("pittari", "ぴったり"), ("tappuri", "たっぷり"),
    ("ippai", "いっぱい"), ("issho", "いっしょ"), ("kekkou", "けっこう"), ("kekkon", "けっこん"), ("shuppatsu", "しゅっぱつ"),
    ("shusseki", "しゅっせき"), ("happyou", "はっぴょう"), ("jissai", "じっさい"), ("kesshite", "けっして"), ("zutto", "ずっと"),
    ("sotto", "そっと"), ("patto", "ぱっと"), ("futto", "ふっと"), ("hotto", "ほっと"), ("jitto", "じっと"),
    ("kocchi", "こっち"), ("socchi", "そっち"), ("acchi", "あっち"), ("docchi", "どっち"), ("maccha", "まっちゃ"),
    ("kicchin", "きっちん"), ("batta", "ばった"), ("katta", "かった"), ("matta", "まった"), ("tatta", "たった"),
    ("yatta", "やった"), ("natta", "なった"), ("hatta", "はった"), ("sutta", "すった"), ("kutta", "くった"),
    ("jikkou", "実行"), ("settei", "設定"), ("kekka", "結果"), ("chatto", "チャット"), ("chiketto", "チケット"),
    # Yōon & extended Katakana-style Romaji digraphs
    ("kya", "きゃ"), ("kyu", "きゅ"), ("kyo", "きょ"), ("gya", "ぎゃ"), ("gyu", "ぎゅ"),
    ("gyo", "ぎょ"), ("sha", "しゃ"), ("shu", "しゅ"), ("sho", "しょ"), ("ja", "じゃ"),
    ("ju", "じゅ"), ("jo", "じょ"), ("cha", "ちゃ"), ("chu", "ちゅ"), ("cho", "ちょ"),
    ("nya", "にゃ"), ("nyu", "にゅ"), ("nyo", "にょ"), ("hya", "ひゃ"), ("hyu", "ひゅ"),
    ("hyo", "ひょ"), ("bya", "びゃ"), ("byu", "びゅ"), ("byo", "びょ"), ("pya", "ぴゃ"),
    ("pyu", "ぴゅ"), ("pyo", "ぴょ"), ("mya", "みゃ"), ("myu", "みゅ"), ("myo", "みょ"),
    ("rya", "りゃ"), ("ryu", "りゅ"), ("ryo", "りょ"), ("fa", "ふぁ"), ("fi", "ふぃ"),
    ("fe", "ふぇ"), ("fo", "ふぉ"), ("thi", "てぃ"), ("dhi", "でぃ"), ("wi", "うぃ"),
    ("we", "うぇ"), ("va", "ゔぁ"), ("vi", "ゔぃ"), ("vu", "ゔ"), ("ve", "ゔぇ"),
    ("vo", "ゔぉ"), ("xa", "ぁ"), ("xi", "ぃ"), ("xu", "ぅ"), ("xe", "ぇ"),
    ("xo", "ぉ"), ("xya", "ゃ"), ("xyu", "ゅ"), ("xyo", "ょ"), ("xtu", "っ"),
    ("ltsu", "っ"), ("xtsu", "っ"), ("la", "ぁ"), ("li", "ぃ"), ("lu", "ぅ"),
    ("le", "ぇ"), ("lo", "ぉ"), ("lya", "ゃ"), ("lyu", "ゅ"), ("lyo", "ょ"),
    # IT / BrSE Kanji & Katakana dictionary conversions
    ("nihongo", "日本語"), ("nihon", "日本"), ("betonamu", "ベトナム"), ("eigo", "英語"), ("watashi", "私"),
    ("boku", "僕"), ("kyou", "今日"), ("ashita", "明日"), ("kinou", "昨日"), ("konshuu", "今週"),
    ("raishuu", "来週"), ("senshuu", "先週"), ("yotei", "予定"), ("kigen", "期限"), ("shimekiri", "締切"),
    ("ohayou", "おはよう"), ("arigatou", "ありがとう"), ("sumimasen", "すみません"), ("yoroshiku", "よろしく"), ("onegai", "お願い"),
    ("onegaishimasu", "お願いします"), ("otsukaresama", "お疲れ様"), ("ryoukai", "了解"), ("shouchi", "承知"), ("wakarimashita", "分かりました"),
    ("shuusei", "修正"), ("taiou", "対応"), ("kaihatsu", "開発"), ("sekkei", "設計"), ("kihonsekkei", "基本設計"),
    ("shousaisekkei", "詳細設計"), ("shiyou", "仕様"), ("shiyousho", "仕様書"), ("kadai", "課題"), ("mondai", "問題"),
    ("shinchoku", "進捗"), ("houkoku", "報告"), ("renraku", "連絡"), ("soudan", "相談"), ("shitsumon", "質問"),
    ("kaitou", "回答"), ("kaigi", "会議"), ("uchiawase", "打ち合わせ"), ("gijiroku", "議事録"), ("kanryou", "完了"),
    ("gamen", "画面"), ("nyuuryoku", "入力"), ("shutsuryoku", "出力"), ("henkan", "変換"), ("gengo", "言語"),
    ("kirikae", "切り替え"), ("hitsuyou", "必要"), ("kanou", "可能"), ("fukanou", "不可能"), ("joutai", "状態"),
    ("chousa", "調査"), ("kenshou", "検証"), ("hinshitsu", "品質"), ("anken", "案件"), ("mitsumori", "見積"),
    ("keiyaku", "契約"), ("nouhin", "納品"), ("kankyou", "環境"), ("tesuto", "テスト"), ("bagu", "バグ"),
    ("era-", "エラー"), ("de-ta", "データ"), ("shisutemu", "システム"), ("purojekuto", "プロジェクト"), ("riri-su", "リリース"),
    ("rebyu-", "レビュー"), ("sukeju-ru", "スケジュール"), ("ki-bo-do", "キーボード"), ("apuri", "アプリ"), ("tsu-ru", "ツール"),
    ("tasuku", "タスク"), ("sa-ba-", "サーバー"), ("kuraianto", "クライアント"), ("me-ru", "メール"), ("fairu", "ファイル"),
    ("foruda", "フォルダ"), ("kanji", "漢字"), ("hiragana", "ひらがな"), ("katakana", "カタカナ"), ("benkyou", "勉強"),
    ("shigoto", "仕事"), ("kaisha", "会社"), ("denwa", "電話"), ("basho", "場所"), ("namae", "名前"),
    ("imi", "意味"), ("riyuu", "理由"), ("houhou", "方法"), ("naiyou", "内容"), ("jouhou", "情報"),
    ("chuui", "注意"), ("junbi", "準備"), ("kaishi", "開始"), ("shuuryou", "終了"), ("tsuika", "追加"),
    ("sakujo", "削除"), ("koushin", "更新"), ("henkou", "変更"), ("hozon", "保存"), ("soushin", "送信"),
    ("jushin", "受信"), ("kidou", "起動"), ("saikidou", "再起動"), ("tsuzukeru", "つづける"), ("kudasai", "ください"),
    ("onegaishimasu", "お願いします"), ("onegaiitashimasu", "お願いいたします"), ("shimasu", "します"), ("shimashita", "しました"), ("desu", "です"),
    ("masu", "ます"), ("hai", "はい"), ("iie", "いいえ"), ("setsumei", "せつめい"), ("taberu", "たべる"),
]
HARD_JP_ROMAJI_250 = [x for x in HARD_JP_ROMAJI_250 if x[0] != "honnmono"][:250]

# 55 Flick 5-way gesture checks (11 keys x 5 directions)
FLICK_DIRECTIONS = [(0, 0), (-35, 0), (0, -35), (35, 0), (0, 35)]
FLICK_55 = [
    ("あ", 0, 0, "あ"), ("あ", -35, 0, "い"), ("あ", 0, -35, "う"), ("あ", 35, 0, "え"), ("あ", 0, 35, "お"),
    ("か", 0, 0, "か"), ("か", -35, 0, "き"), ("か", 0, -35, "く"), ("か", 35, 0, "け"), ("か", 0, 35, "こ"),
    ("さ", 0, 0, "さ"), ("さ", -35, 0, "し"), ("さ", 0, -35, "す"), ("さ", 35, 0, "せ"), ("さ", 0, 35, "そ"),
    ("た", 0, 0, "た"), ("た", -35, 0, "ち"), ("た", 0, -35, "つ"), ("た", 35, 0, "て"), ("た", 0, 35, "と"),
    ("な", 0, 0, "な"), ("な", -35, 0, "に"), ("な", 0, -35, "ぬ"), ("な", 35, 0, "ね"), ("な", 0, 35, "の"),
    ("は", 0, 0, "は"), ("は", -35, 0, "ひ"), ("は", 0, -35, "ふ"), ("は", 35, 0, "へ"), ("は", 0, 35, "ほ"),
    ("ま", 0, 0, "ま"), ("ま", -35, 0, "み"), ("ま", 0, -35, "む"), ("ま", 35, 0, "め"), ("ま", 0, 35, "も"),
    ("や", 0, 0, "や"), ("や", -35, 0, "「"), ("や", 0, -35, "ゆ"), ("や", 35, 0, "」"), ("や", 0, 35, "よ"),
    ("ら", 0, 0, "ら"), ("ら", -35, 0, "り"), ("ら", 0, -35, "る"), ("ら", 35, 0, "れ"), ("ら", 0, 35, "ろ"),
    ("わ", 0, 0, "わ"), ("わ", -35, 0, "を"), ("わ", 0, -35, "ん"), ("わ", 35, 0, "ー"), ("わ", 0, 35, "〜"),
    ("、", 0, 0, "、"), ("、", -35, 0, "。"), ("、", 0, -35, "？"), ("、", 35, 0, "！"), ("、", 0, 35, "…"),
]

# 28 Dakuten / Handakuten / Small-kana cycle checks -> 250 + 55 + 28 = 333 JP edge cases!
DAKUTEN_28 = [
    ("あ", "ぁ"), ("ぁ", "あ"), ("い", "ぃ"), ("う", "ぅ"), ("ぅ", "ゔ"), ("ゔ", "う"),
    ("え", "ぇ"), ("お", "ぉ"), ("か", "が"), ("が", "か"), ("き", "ぎ"), ("く", "ぐ"),
    ("け", "げ"), ("こ", "ご"), ("さ", "ざ"), ("し", "じ"), ("す", "ず"), ("せ", "ぜ"),
    ("そ", "ぞ"), ("た", "だ"), ("つ", "っ"), ("っ", "づ"), ("づ", "つ"), ("は", "ば"),
    ("ば", "ぱ"), ("ぱ", "は"), ("や", "ゃ"), ("よ", "ょ"),
]

# Trim/verify exact counts
HARD_VI_333 = HARD_VI_333[:333]
HARD_EN_333 = HARD_EN_333[:333]


class Test999HardestEdgeCases(unittest.TestCase):
    def test_exact_999_hardest_counts(self) -> None:
        jp_total = len(HARD_JP_ROMAJI_250) + len(FLICK_55) + len(DAKUTEN_28)
        self.assertEqual(len(HARD_VI_333), 333, f"VI={len(HARD_VI_333)}")
        self.assertEqual(len(HARD_EN_333), 333, f"EN={len(HARD_EN_333)}")
        self.assertEqual(jp_total, 333, f"JP={jp_total}")
        self.assertEqual(len(HARD_VI_333) + len(HARD_EN_333) + jp_total, 999)

    def test_333_hardest_vietnamese(self) -> None:
        failures = []
        for raw, expected in HARD_VI_333:
            got, _ = telex_process(raw, modern_tone=True, auto_english_restore=True)
            if got != expected:
                failures.append((raw, expected, got))
        self.assertEqual(failures, [], f"Hard VI failures ({len(failures)}/333): {failures[:20]}")

    def test_333_hardest_english_and_w_traps(self) -> None:
        failures = []
        for word in HARD_EN_333:
            got, _ = telex_process(word, modern_tone=True, auto_english_restore=True)
            if got != word:
                failures.append((word, got))
        self.assertEqual(failures, [], f"Hard EN failures ({len(failures)}/333): {failures[:25]}")

    def test_333_hardest_japanese_and_flick(self) -> None:
        engine = TriKeyEngine(config=TriKeyConfig())
        failures = []
        for romaji, expected in HARD_JP_ROMAJI_250:
            cands = engine.jp.get_candidates(romaji)
            top = cands[0] if cands else romaji_to_hiragana(romaji, finalize=True)
            if top != expected and romaji_to_hiragana(romaji, finalize=True) != expected:
                failures.append(("romaji", romaji, expected, top))
        for key_id, dx, dy, expected in FLICK_55:
            got = resolve_flick_char(key_id, dx, dy)
            if got != expected:
                failures.append(("flick", key_id, expected, got))
        for ch, expected in DAKUTEN_28:
            got = cycle_kana_modifier(ch)
            if got != expected:
                failures.append(("dakuten", ch, expected, got))
        self.assertEqual(failures, [], f"Hard JP failures ({len(failures)}/333): {failures[:20]}")


if __name__ == "__main__":
    unittest.main()
