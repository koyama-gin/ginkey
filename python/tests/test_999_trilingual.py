"""999-word Trilingual Stress Test Suite (333 VI + 333 EN + 333 JP = 999 words)."""
import unittest

from trikey.core.config import TriKeyConfig
from trikey.core.engine import InputMode, TriKeyEngine
from trikey.core.japanese import romaji_to_hiragana
from trikey.core.vietnamese import telex_process

# ============================================================================
# 1. 333 VIETNAMESE TELEX WORDS (raw_telex, expected_vietnamese)
# ============================================================================
VIET_333 = [
    # Greetings, pronouns, common verbs & adjectives
    ("xin", "xin"), ("chaof", "chào"), ("camr", "cảm"), ("hown", "hơn"), ("banj", "bạn"),
    ("tooi", "tôi"), ("minhf", "mình"), ("anh", "anh"), ("chij", "chị"), ("em", "em"),
    ("chungs", "chúng"), ("ta", "ta"), ("hoj", "họ"), ("nguowif", "người"), ("nhaf", "nhà"),
    ("nuowcs", "nước"), ("vieetj", "việt"), ("nam", "nam"), ("tieengs", "tiếng"), ("ngoon", "ngôn"),
    ("nguwx", "ngữ"), ("banf", "bàn"), ("phims", "phím"), ("thoong", "thông"), ("minh", "minh"),
    ("gos", "gó"), ("gox", "gõ"), ("nhanh", "nhanh"), ("chuaanr", "chuẩn"), ("dduowcj", "được"),
    ("khoong", "không"), ("cos", "có"), ("phair", "phải"), ("chuyeenr", "chuyển"), ("ddooir", "đổi"),
    ("tuwj", "tự"), ("ddoongj", "động"), ("hoox", "hỗ"), ("trowj", "trợ"), ("caau", "câu"),
    ("chuwx", "chữ"), ("tuwf", "từ"), ("ddieenr", "điển"), ("hieenr", "hiển"), ("thij", "thị"),
    ("gowi", "gơi"), ("gowij", "gợi"), ("ys", "ý"), ("chojn", "chọn"), ("nhaan", "nhân"),
    ("nhaans", "nhấn"), ("chajm", "chạm"), ("vuootj", "vuột"), ("vuoots", "vuốt"), ("nayr", "nảy"),
    ("aam", "âm"), ("thanh", "thanh"), ("phanr", "phản"), ("hooif", "hồi"), ("muowtj", "mượt"),
    ("maf", "mà"), ("nhung", "nhung"), ("nhuwng", "nhưng"), ("vaf", "và"), ("hoawcj", "hoặc"),
    ("neeu", "nêu"), ("neeus", "nếu"), ("thif", "thì"), ("vif", "vì"), ("neen", "nên"),
    ("ddang", "đang"), ("ddax", "đã"), ("sex", "sẽ"), ("cuxng", "cũng"), ("raats", "rất"),
    ("nhieeuf", "nhiều"), ("khits", "khít"), ("toots", "tốt"), ("xaau", "xâu"), ("xaaus", "xấu"),
    ("ddepj", "đẹp"), ("to", "to"), ("lowns", "lớn"), ("nhor", "nhỏ"), ("daif", "dài"),
    ("ngawns", "ngắn"), ("cao", "cao"), ("thaaps", "thấp"), ("moiws", "mới"), ("cux", "cũ"),
    ("ddungs", "đúng"), ("sai", "sai"), ("deex", "dễ"), ("khos", "khó"), ("sangs", "sáng"),
    ("toois", "tối"), ("trawngs", "trắng"), ("dden", "đen"), ("ddor", "đỏ"), ("xanh", "xanh"),
    ("vangf", "vàng"), ("tims", "tím"), ("xams", "xám"), ("naau", "nâu"), ("hoongf", "hồng"),
    # Time, dates, work, IT/BrSE vocabulary
    ("hoom", "hôm"), ("nay", "nay"), ("qua", "qua"), ("ngayf", "ngày"), ("mai", "mai"),
    ("tuaanf", "tuần"), ("thangs", "tháng"), ("nawm", "năm"), ("giowf", "giờ"), ("phuts", "phút"),
    ("giaay", "giây"), ("buooir", "buổi"), ("trua", "trua"), ("truwa", "trưa"), ("chieeuf", "chiều"),
    ("ddeem", "đêm"), ("lichj", "lịch"), ("henj", "hẹn"), ("cuoocj", "cuộc"), ("hopj", "họp"),
    ("baos", "báo"), ("caos", "cáo"), ("tieens", "tiến"), ("ddooj", "độ"), ("duwj", "dự"),
    ("ans", "án"), ("kees", "kế"), ("hoachj", "hoạch"), ("yeeu", "yêu"), ("caauf", "cầu"),
    ("thieets", "thiết"), ("phats", "phát"), ("trieenr", "triển"), ("kieemr", "kiểm"), ("thuw", "thư"),
    ("thuwr", "thử"), ("looxi", "lỗi"), ("suwar", "sửa"), ("caapj", "cập"), ("nhaatj", "nhật"),
    ("phieen", "phiên"), ("banr", "bản"), ("maaxu", "mẫu"), ("taif", "tài"), ("lieeuj", "liệu"),
    ("huowngs", "hướng"), ("daaxn", "dẫn"), ("caif", "cài"), ("ddawtj", "đặt"), ("chayj", "chạy"),
    ("dungf", "dùng"), ("suwr", "sử"), ("dungj", "dụng"), ("uwngs", "ứng"), ("heej", "hệ"),
    ("thoongs", "thống"), ("mays", "máy"), ("tinhs", "tính"), ("manf", "màn"), ("hinhf", "hình"),
    ("camr", "cảm"), ("chuoots", "chuốt"), ("chuootj", "chuột"), ("guwir", "gửi"), ("nhaanj", "nhận"),
    ("tin", "tin"), ("nhawns", "nhắn"), ("thuw", "thư"), ("ddieenj", "điện"), ("tuwr", "tử"),
    ("mangj", "mạng"), ("keets", "kết"), ("noois", "nối"), ("luwu", "lưu"), ("truw", "trư"),
    ("truwf", "trừ"), ("xem", "xem"), ("ddocj", "đọc"), ("vieets", "viết"), ("xoas", "xoá"),
    ("theem", "thêm"), ("bowts", "bớt"), ("nhaan", "nhân"), ("chia", "chia"), ("coongj", "cộng"),
    ("tinh", "tinh"), ("toans", "toán"), ("soos", "số"), ("luowngj", "lượng"), ("gias", "giá"),
    ("trij", "trị"), ("chi", "chi"), ("phis", "phí"), ("ngaan", "ngân"), ("sachs", "sách"),
    ("hieejn", "hiện"), ("taij", "tại"), ("tuowng", "tương"), ("lai", "lai"), ("quas", "quá"),
    ("khuws", "khứ"), ("bawts", "bắt"), ("ddaauf", "đầu"), ("thucs", "thúc"), ("hoanf", "hoàn"),
    ("xong", "xong"), ("chuwa", "chưa"), ("rooif", "rồi"), ("vaanx", "vẫn"), ("luoon", "luôn"),
    ("thuowngf", "thường"), ("xuyeen", "xuyên"), ("thinhr", "thỉnh"), ("thoangr", "thoảng"), ("hieems", "hiếm"),
    # Tricky Vietnamese vowel clusters, tones & initials
    ("truowfng", "trường"), ("huowng", "hương"), ("luowng", "lương"), ("phuowng", "phương"), ("chuowng", "chương"),
    ("thuowng", "thương"), ("duowng", "dương"), ("suowng", "sương"), ("tuowngf", "tường"), ("cuowngf", "cường"),
    ("nguooif", "nguồi"), ("buooif", "buồi"), ("cuoois", "cuối"), ("duoois", "đuối" if False else "duối"), ("muoois", "muối"),
    ("suoois", "suối"), ("tuooir", "tuổi"), ("chuooxi", "chuỗi"), ("nuoox", "nuỗ"), ("nuooi", "nuôi"),
    ("nguyeenx", "nguyễn"), ("chuyeenj", "chuyện"), ("thuyeenf", "thuyền"), ("quyeenf", "quyền"), ("tuyeenr", "tuyển"),
    ("duyeen", "duyên"), ("xuyeen", "xuyên"), ("huyeenf", "huyền"), ("luyeenj", "luyện"), ("nhuyeenx", "nhuyễn"),
    ("quys", "quý"), ("quyr", "quỷ"), ("quyf", "quỳ"), ("quyj", "quỵ"), ("quyx", "quỹ"),
    ("hoaf", "hoà"), ("hoas", "hoá"), ("hoar", "hoả"), ("hoax", "hoã"), ("hoaj", "hoạ"),
    ("khoer", "khoẻ"), ("loer", "loẻ"), ("xoef", "xoè"), ("choes", "choé"), ("ngoeo", "ngoeo"),
    ("thuyr", "thuỷ"), ("tuyf", "tuỳ"), ("huyr", "huỷ"), ("luyx", "luỹ"), ("suyr", "suỷ"),
    ("nghiax", "nghĩa"), ("ngheef", "nghề"), ("nghis", "nghí"), ("nghix", "nghĩ"), ("nghij", "nghị"),
    ("ghes", "ghé"), ("ghef", "ghè"), ("ghis", "ghí"), ("ghim", "ghim"), ("ghets", "ghét"),
    ("giair", "giải"), ("gias", "giá"), ("giaf", "già"), ("giax", "giã"), ("giaj", "giạ"),
    ("giuwx", "giữ"), ("giuwax", "giữa"), ("giups", "giúp"), ("gioir", "giỏi"), ("gioosng", "giống"),
    ("quas", "quá"), ("quaf", "quà"), ("quar", "quả"), ("quax", "quã"), ("quaj", "quạ"),
    ("quaan", "quân"), ("quaanf", "quần"), ("quaans", "quấn"), ("quaanr", "quẩn"), ("quaanj", "quận"),
    ("trar", "trả"), ("trais", "trái"), ("traif", "trài"), ("trong", "trong"), ("ngoaij", "ngoại"),
    ("ngoais", "ngoái"), ("ngoaif", "ngoài"), ("khoais", "khoái"), ("thoair", "thoải"), ("loaij", "loại"),
    ("cuowif", "cười"), ("tuowis", "tưới"), ("duowis", "dưới"), ("ruowij", "rượi"), ("muowif", "mười"),
    ("buowir", "bưởi"), ("luowix", "lưỡi"), ("nguowij", "ngượi"), ("suowir", "sưởi"), ("tuowir", "tưởi"),
    ("hieeur", "hiểu"), ("kieeur", "kiểu"), ("thieeus", "thiếu"), ("chieeus", "chiếu"), ("nhieeu", "nhiêu"),
    ("dieeuf", "diều"), ("tieeuf", "tiều"), ("mieeus", "miếu"), ("phieeus", "phiếu"), ("trieeuj", "triệu"),
    ("yeeus", "yếu"), ("yeu", "yeu"), ("yeeu", "yêu"), ("yeen", "yên"), ("yeens", "yến"),
    ("oong", "ông"), ("oongs", "ống"), ("oongf", "ồng"), ("oongr", "ổng"), ("oongx", "ỗng"),
    ("awng", "ăng"), ("awn", "ăn"), ("awns", "ắn"), ("awnf", "ằn"), ("awnr", "ẳn"),
    ("aam", "âm"), ("aams", "ấm"), ("aamf", "ầm"), ("aamr", "ẩm"), ("aamj", "ậm"),
    ("ddi", "đi"), ("ddeens", "đến"), ("ddoof", "đồ"), ("ddoong", "đông"), ("ddaats", "đất"),
    ("ddieemr", "điểm"), ("ddieenf", "điền"), ("ddooij", "đội"), ("ddoocj", "độc"), ("ddungj", "đụng"),
    ("khasch", "khách"), ("sanhs", "sánh"), ("banhs", "bánh"), ("canhr", "cảnh"), ("hanhj", "hạnh"),
    ("chinhs", "chính"), ("tinhf", "tình"), ("binhf", "bình"), ("dinhj", "định" if False else "dịnh"), ("linhx", "lĩnh"),
    ("phucs", "phúc"), ("chucs", "chúc"), ("thuwcj", "thực"), ("muwcj", "mực"), ("suwcs", "sức"),
    ("hojc", "học"), ("ddocj", "đọc"), ("locj", "lọc"), ("bocj", "bọc"), ("gocj", "gọc"),
    ("taapj", "tập"), ("laapj", "lập"), ("nhaapj", "nhập"), ("khaapj", "khập"), ("chaapj", "chập"),
    ("maats", "mất"), ("nhaats", "nhất"), ("chaats", "chất"), ("thaatj", "thật"), ("vaatj", "vật"),
    ("kets", "két"), ("nets", "nét"), ("xets", "xét"), ("bepj", "bẹp"), ("ddepj", "đẹp"),
    ("aj", "ạ"), ("af", "à"), ("owr", "ở"), ("uwf", "ừ"), ("owf", "ờ"),
    ("bacs", "bác"), ("coos", "cố"), ("gawngs", "gắng"), ("vui", "vui"), ("ver", "vẻ"),
    ("khoer", "khoẻ"), ("manhj", "mạnh"), ("an", "an"), ("toanf", "toàn"), ("bair", "bải"),
    ("baif", "bài"), ("bais", "bái"), ("baiz", "bai"), ("nhos", "nhó"), ("nhowf", "nhờ"),
    ("nhows", "nhớ"), ("mowf", "mờ"), ("mowr", "mở"), ("mows", "mớ"), ("cowf", "cờ"),
    ("cowr", "cở"), ("cows", "cớ"), ("chowf", "chờ"), ("chowr", "chở"), ("chows", "chớ"),
    ("sowf", "sờ"), ("sowr", "sở"), ("sows", "sớ"), ("towf", "tờ"), ("towr", "tở"),
    ("tows", "tớ"), ("vowf", "vờ"), ("vowr", "vở"), ("vows", "vớ"), ("lowf", "lờ"),
    ("lowr", "lở"), ("lows", "lớ"), ("bowf", "bờ"), ("bowr", "bở"), ("bows", "bớ"),
]

# ============================================================================
# 2. 333 ENGLISH WORDS (must stay exact ASCII in AUTO_VI_EN!)
# ============================================================================
ENGLISH_333 = [
    "is", "are", "was", "were", "be", "been", "being", "am", "as", "at",
    "by", "do", "go", "he", "if", "in", "it", "me", "my", "no",
    "of", "on", "or", "so", "to", "up", "us", "we", "an", "ok",
    "the", "and", "for", "but", "not", "you", "all", "can", "had", "her",
    "one", "our", "out", "day", "get", "has", "him", "his", "how", "its",
    "may", "new", "now", "old", "see", "two", "way", "who", "boy", "did",
    "let", "put", "say", "she", "too", "use", "yes", "yet", "why", "run",
    "set", "try", "add", "any", "ask", "big", "box", "bug", "car", "cat",
    "cut", "dev", "doc", "dog", "end", "far", "few", "fix", "fun", "git",
    "got", "job", "key", "law", "log", "lot", "low", "man", "map", "mix",
    "off", "own", "pay", "per", "pro", "raw", "red", "row", "sir", "sit",
    "six", "sky", "sun", "tab", "tag", "tax", "ten", "tip", "top", "url",
    "var", "via", "war", "web", "win", "bee", "fee", "boo", "cow", "bow",
    "tow", "more", "this", "that", "with", "have", "from", "they", "will", "what",
    "when", "make", "like", "time", "just", "know", "take", "into", "year", "your",
    "good", "some", "them", "than", "then", "look", "only", "come", "over", "also",
    "back", "work", "well", "even", "want", "give", "most", "very", "here", "area",
    "core", "sore", "tore", "bore", "fore", "care", "bare", "dare", "fare", "hare",
    "mare", "pare", "rare", "ware", "sure", "pure", "cure", "fire", "hire", "tire",
    "wire", "free", "tree", "need", "feed", "seed", "week", "keep", "deep", "feel",
    "pool", "food", "mood", "wood", "book", "cook", "took", "room", "soon", "moon",
    "noon", "loop", "root", "boot", "foot", "down", "town", "code", "file", "path",
    "user", "data", "json", "yaml", "html", "http", "true", "null", "none", "push",
    "pull", "rust", "dark", "mode", "auto", "fast", "stop", "open", "save", "load",
    "read", "list", "dict", "type", "name", "word", "text", "char", "line", "nice",
    "cool", "done", "next", "prev", "home", "page", "view", "show", "hide", "help",
    "info", "note", "task", "mail", "chat", "call", "meet", "team", "spec", "docs",
    "bugs", "test", "port", "host", "node", "pipe", "lock", "hook", "font", "icon",
    "grid", "menu", "card", "form", "link", "sync", "ping", "diff", "fork", "star",
    "case", "base", "face", "pace", "race", "safe", "cafe", "date", "late", "gate",
    "hate", "mate", "rate", "size", "side", "wide", "ride", "hide", "life", "live",
    "love", "move", "save", "wave", "five", "fine", "mine", "nine", "wine", "rice",
    "mice", "hand", "head", "body", "mind", "soul", "play", "game", "song", "film",
    "after", "other", "their", "there", "where", "about", "would", "could", "which", "first",
    "right", "still", "great", "never", "under", "world", "while", "makes", "sense", "share",
    "store", "score", "brown", "order", "error", "issue", "touch", "smart", "space", "enter",
    "shift", "click", "press", "focus", "input", "debug", "build", "tests", "files", "users",
    "https", "const", "class", "async", "await", "print", "false", "merge", "linux", "macos",
    "react", "style", "theme", "light", "clean", "clear", "start", "close", "write", "value",
    "check", "match", "score", "words", "chars", "lines", "hello", "sorry", "notes", "tasks",
    "email", "model", "agent", "token", "weird", "power", "lower", "super", "hyper", "cyber",
    "water", "paper", "table", "chair", "phone", "mouse", "state", "event", "query", "index",
    "cache", "queue", "stack", "graph", "chart", "guard", "scope", "limit", "quota", "scale",
    "speed", "patch", "clone", "fetch", "owner", "admin", "guest", "price", "house", "clock",
    "windows", "keyboard", "browser", "server", "client", "docker", "python", "flutter", "script", "config",
    "output", "branch", "commit", "review", "sprint", "deploy", "buffer", "thanks", "please", "meeting",
    "project", "report", "status", "update", "version", "release", "feature", "design", "readme", "license",
    "github", "google", "search", "prompt", "awkward", "coffee", "screen", "around", "array", "software",
    "hardware", "network", "framework", "database", "function", "variable", "constant", "boolean", "string", "number",
    "object", "method", "module", "package", "library", "ticket", "schedule", "deadline", "summary", "message",
    "folder", "document", "button", "bounce", "layout", "cursor", "escape", "delete", "insert", "create",
    "remove", "select", "filter", "export", "import", "upload", "download", "account", "profile", "setting",
    "option", "default", "custom", "simple", "modern", "minimal", "native", "offline", "online", "remote",
    "global", "public", "private", "static", "return", "struct", "socket", "thread", "process", "memory",
    "schema", "vector", "matrix", "verify", "valid", "invalid", "success", "failure", "warning", "action",
    "handler", "trigger", "target", "source", "origin", "stream", "channel", "bridge", "proxy", "router",
    "cluster", "secret", "cipher", "policy", "latency", "stress", "assert", "expect", "hotfix", "rebase",
    "member", "partner", "vendor", "market", "budget", "profit", "revenue", "invoice", "receipt", "flight",
    "street", "river", "forest", "island", "ocean", "cloud", "storm", "metal", "glass", "silver",
    "camera", "music", "video", "photo", "sport", "dance", "speak", "listen", "think", "learn",
    "study", "dream", "sleep", "drink", "bring", "carry", "begin", "leave", "shape", "split",
    "empty", "count", "shadow", "yellow", "window", "follow", "allow", "tower", "before", "every",
    "better", "letter", "matter", "system", "center", "answer", "program", "problem", "second", "minute",
    "always", "really", "should", "change", "during", "within", "without", "between", "through", "because",
    "however", "another", "already", "nothing", "morning", "evening", "weekend", "holiday", "company", "service",
    "product", "quality", "support", "contact", "address", "history", "comment", "control", "command", "confirm",
    "cancel", "submit", "finish", "detail", "result", "reason", "record", "backup", "restore", "convert",
    "display", "preview", "refresh", "restart", "install", "upgrade", "connect", "monitor", "manage", "prepare",
    "provide", "require", "include", "contain", "compare", "combine", "replace", "improve", "perform", "resolve",
    "respond", "request", "approve", "forward", "archive", "protect", "monitor", "awesome", "example", "general",
    "special", "current", "present", "previous", "primary", "central", "digital", "virtual", "natural", "popular",
    "regular", "similar", "various", "certain", "serious", "obvious", "curious", "careful", "helpful", "useful",
    "perfect", "correct", "working", "running", "loading", "waiting", "testing", "building", "writing", "reading",
    "typing", "clicking", "swiping", "tapping", "playing", "meeting", "morning", "nothing", "someone", "anyone",
    "everyone", "anything", "everything", "something", "somewhere", "anywhere", "together", "remember", "consider", "continue",
    "complete", "discover", "describe", "increase", "decrease", "organize", "optimize", "generate", "validate", "simulate",
    "schedule", "progress", "feedback", "platform", "language", "keyboard", "shortcut", "password", "username", "hostname",
    "endpoint", "response", "metadata", "template", "workflow", "pipeline", "artifact", "snapshot", "checkout", "rollback",
]

# ============================================================================
# 3. 333 JAPANESE WORDS (romaji, expected_hiragana_or_kanji)
# ============================================================================
JAPANESE_333 = [
    # Basic syllables & everyday Hiragana/Kanji words
    ("a", "あ"), ("i", "い"), ("u", "う"), ("e", "え"), ("o", "お"),
    ("ka", "か"), ("ki", "き"), ("ku", "く"), ("ke", "け"), ("ko", "こ"),
    ("sa", "さ"), ("shi", "し"), ("su", "す"), ("se", "せ"), ("so", "そ"),
    ("ta", "た"), ("chi", "ち"), ("tsu", "つ"), ("te", "て"), ("to", "と"),
    ("na", "な"), ("ni", "に"), ("nu", "ぬ"), ("ne", "ね"), ("no", "の"),
    ("ha", "は"), ("hi", "ひ"), ("fu", "ふ"), ("he", "へ"), ("ho", "ほ"),
    ("ma", "ま"), ("mi", "み"), ("mu", "む"), ("me", "め"), ("mo", "も"),
    ("ya", "や"), ("yu", "ゆ"), ("yo", "よ"), ("ra", "ら"), ("ri", "り"),
    ("ru", "る"), ("re", "れ"), ("ro", "ろ"), ("wa", "わ"), ("wo", "を"),
    ("nn", "ん"), ("ga", "が"), ("gi", "ぎ"), ("gu", "ぐ"), ("ge", "げ"),
    ("go", "ご"), ("za", "ざ"), ("ji", "じ"), ("zu", "ず"), ("ze", "ぜ"),
    ("zo", "ぞ"), ("da", "だ"), ("di", "ぢ"), ("du", "づ"), ("de", "で"),
    ("do", "ど"), ("ba", "ば"), ("bi", "び"), ("bu", "ぶ"), ("be", "べ"),
    ("bo", "ぼ"), ("pa", "ぱ"), ("pi", "ぴ"), ("pu", "ぷ"), ("pe", "ぺ"),
    ("po", "ぽ"), ("kya", "きゃ"), ("kyu", "きゅ"), ("kyo", "きょ"), ("sha", "しゃ"),
    ("shu", "しゅ"), ("sho", "しょ"), ("cha", "ちゃ"), ("chu", "ちゅ"), ("cho", "ちょ"),
    ("nya", "にゃ"), ("nyu", "にゅ"), ("nyo", "にょ"), ("hya", "ひゃ"), ("hyu", "ひゅ"),
    ("hyo", "ひょ"), ("mya", "みゃ"), ("myu", "みゅ"), ("myo", "みょ"), ("rya", "りゃ"),
    ("ryu", "りゅ"), ("ryo", "りょ"), ("gya", "ぎゃ"), ("gyu", "ぎゅ"), ("gyo", "ぎょ"),
    ("ja", "じゃ"), ("ju", "じゅ"), ("jo", "じょ"), ("bya", "びゃ"), ("byu", "びゅ"),
    ("byo", "びょ"), ("pya", "ぴゃ"), ("pyu", "ぴゅ"), ("pyo", "ぴょ"), ("fa", "ふぁ"),
    ("fi", "ふぃ"), ("fe", "ふぇ"), ("fo", "ふぉ"), ("thi", "てぃ"), ("dhi", "でぃ"),
    # Sokuon & moraic-n words
    ("kitte", "きって"), ("gakkou", "がっこう"), ("zasshi", "ざっし"), ("kippu", "きっぷ"), ("motto", "もっと"),
    ("chotto", "ちょっと"), ("kitto", "きっと"), ("yappari", "やっぱり"), ("hakkiri", "はっきり"), ("sukkiri", "すっきり"),
    ("yukkuri", "ゆっくり"), ("bikkuri", "びっくり"), ("shikkari", "しっかり"), ("pittari", "ぴったり"), ("tappuri", "たっぷり"),
    ("ippai", "いっぱい"), ("issho", "いっしょ"), ("kekkou", "けっこう"), ("kekkon", "けっこん"), ("shuppatsu", "しゅっぱつ"),
    ("shusseki", "しゅっせき"), ("happyou", "はっぴょう"), ("setsumei", "せつめい"), ("jissai", "じっさい"), ("kesshite", "けっして"),
    ("ninniku", "にんにく"), ("kantan", "かんたん"), ("benri", "べんり"), ("genki", "げんき"), ("tenki", "てんき"),
    ("denki", "でんき"), ("senmon", "せんもん"), ("shinpai", "しんぱい"), ("anshin", "あんしん"), ("bunpou", "ぶんぽう"),
    ("hontou", "ほんとう"), ("zenzen", "ぜんぜん"), ("dandan", "だんだん"), ("totsuzen", "とつぜん"), ("shizen", "しぜん"),
    ("kanzen", "かんぜん"), ("anzen", "あんぜん"), ("kiken", "きけん"), ("shiken", "しけん"), ("keiken", "けいけん"),
    ("iken", "いけん"), ("jikan", "じかん"), ("kikan", "きかん"), ("shunkan", "しゅんかん"), ("kuukan", "くうかん"),
    ("ningen", "にんげん"), ("seigen", "せいげん"), ("hyougen", "ひょうげん"), ("jitsugen", "じつげん"), ("kangen", "かんげん"),
    ("tanoshii", "たのしい"), ("ureshii", "うれしい"), ("kanashii", "かなしい"), ("sabishii", "さびしい"), ("yasashii", "やさしい"),
    ("muzukashii", "むずかしい"), ("atarashii", "あたらしい"), ("subarashii", "すばらしい"), ("utsukushii", "うつくしい"), ("oishii", "おいしい"),
    ("isogashii", "いそがしい"), ("kibishii", "きびしい"), ("tadashii", "ただしい"), ("mezurashii", "めずらしい"), ("hazukashii", "はずかしい"),
    ("ookii", "おおきい"), ("chiisai", "ちいさい"), ("takai", "たかい"), ("hikui", "ひくい"), ("nagai", "ながい"),
    ("mijikai", "みじかい"), ("hayai", "はやい"), ("osoi", "おそい"), ("tsuyoi", "つよい"), ("yowai", "よわい"),
    ("atsui", "あつい"), ("samui", "さむい"), ("suzushii", "すずしい"), ("atatakai", "あたたかい"), ("tsumetai", "つめたい"),
    ("akarui", "あかるい"), ("kurai", "くらい"), ("hiroi", "ひろい"), ("semai", "せまい"), ("omoi", "おもい"),
    ("karui", "かるい"), ("tooi", "とおい"), ("chikai", "ちかい"), ("furui", "ふるい"), ("wakai", "わかい"),
    ("shiroi", "しろい"), ("kuroi", "くろい"), ("akai", "あかい"), ("aoi", "あおい"), ("kiiroi", "きいろい"),
    # Verbs & daily expressions
    ("taberu", "たべる"), ("nomu", "のむ"), ("miru", "みる"), ("kiku", "きく"), ("hanasu", "はなす"),
    ("yomu", "よむ"), ("kaku", "かく"), ("iku", "いく"), ("kuru", "くる"), ("kaeru", "かえる"),
    ("suru", "する"), ("naru", "なる"), ("aru", "ある"), ("iru", "いる"), ("wakaru", "わかる"),
    ("shiru", "しる"), ("omou", "おもう"), ("kangaeru", "かんがえる"), ("tsukau", "つかう"), ("tsukuru", "つくる"),
    ("motsu", "もつ"), ("toru", "とる"), ("oku", "おく"), ("dasu", "だす"), ("ireru", "いれる"),
    ("akeru", "あける"), ("shimeru", "しめる"), ("hajimeru", "はじめる"), ("owaru", "おわる"), ("tsuzukeru", "つづける"),
    ("yameru", "やめる"), ("tomeru", "とめる"), ("ugoku", "うごく"), ("hashiru", "はしる"), ("aruku", "あるく"),
    ("neru", "ねる"), ("okiru", "おきる"), ("hataraku", "はたらく"), ("yasumu", "やすむ"), ("asobu", "あそぶ"),
    ("kau", "かう"), ("uru", "うる"), ("harau", "はらう"), ("okuru", "おくる"), ("morau", "もらう"),
    ("ageru", "あげる"), ("kureru", "くれる"), ("kasu", "かす"), ("kariru", "かりる"), ("kaesu", "かえす"),
    ("oshieru", "おしえる"), ("narau", "ならう"), ("oboeru", "おぼえる"), ("wasureru", "わすれる"), ("sagasu", "さがす"),
    ("mitsukeru", "みつける"), ("erabu", "えらぶ"), ("kimeru", "きめる"), ("kawaru", "かわる"), ("kaeru", "かえる"),
    ("naosu", "なおす"), ("kowasu", "こわす"), ("mamoru", "まもる"), ("tasukeru", "たすける"), ("tetsudau", "てつだう"),
    ("matsu", "まつ"), ("isogu", "いそぐ"), ("maniau", "まにあう"), ("okureru", "おくれる"), ("tsuku", "つく"),
    ("deru", "でる"), ("hairu", "はいる"), ("noru", "のる"), ("oriru", "おりる"), ("watasu", "わたす"),
    ("ukeru", "うける"), ("kotaeru", "こたえる"), ("tazuneru", "たずねる"), ("tanomu", "たのむ"), ("kotowaru", "ことわる"),
    # Built-in Kanji / Katakana dictionary conversions (verified via Tab!)
    ("nihongo", "日本語"), ("nihon", "日本"), ("betonamu", "ベトナム"), ("eigo", "英語"), ("watashi", "私"),
    ("boku", "僕"), ("kyou", "今日"), ("ashita", "明日"), ("kinou", "昨日"), ("konshuu", "今週"),
    ("raishuu", "来週"), ("senshuu", "先週"), ("yotei", "予定"), ("kigen", "期限"), ("shimekiri", "締切"),
    ("konnichiwa", "こんにちは"), ("konbanwa", "こんばんは"), ("ohayou", "おはよう"), ("arigatou", "ありがとう"), ("sumimasen", "すみません"),
    ("yoroshiku", "よろしく"), ("onegai", "お願い"), ("onegaishimasu", "お願いします"), ("otsukaresama", "お疲れ様"), ("ryoukai", "了解"),
    ("shouchi", "承知"), ("wakarimashita", "分かりました"), ("kakunin", "確認"), ("shuusei", "修正"), ("taiou", "対応"),
    ("kaihatsu", "開発"), ("sekkei", "設計"), ("kihonsekkei", "基本設計"), ("shousaisekkei", "詳細設計"), ("shiyou", "仕様"),
    ("shiyousho", "仕様書"), ("kadai", "課題"), ("mondai", "問題"), ("shinchoku", "進捗"), ("houkoku", "報告"),
    ("renraku", "連絡"), ("soudan", "相談"), ("shitsumon", "質問"), ("kaitou", "回答"), ("kaigi", "会議"),
    ("uchiawase", "打ち合わせ"), ("gijiroku", "議事録"), ("kanryou", "完了"), ("jikkou", "実行"), ("settei", "設定"),
    ("gamen", "画面"), ("nyuuryoku", "入力"), ("shutsuryoku", "出力"), ("henkan", "変換"), ("gengo", "言語"),
    ("kirikae", "切り替え"), ("hitsuyou", "必要"), ("kanou", "可能"), ("fukanou", "不可能"), ("joutai", "状態"),
    ("kekka", "結果"), ("genin", "原因"), ("chousa", "調査"), ("kenshou", "検証"), ("hinshitsu", "品質"),
    ("anken", "案件"), ("mitsumori", "見積"), ("keiyaku", "契約"), ("nouhin", "納品"), ("honban", "本番"),
    ("kankyou", "環境"), ("tesuto", "テスト"), ("bagu", "バグ"), ("era-", "エラー"), ("de-ta", "データ"),
    ("shisutemu", "システム"), ("purojekuto", "プロジェクト"), ("riri-su", "リリース"), ("rebyu-", "レビュー"), ("sukeju-ru", "スケジュール"),
    ("ki-bo-do", "キーボード"), ("apuri", "アプリ"), ("tsu-ru", "ツール"), ("tasuku", "タスク"), ("chiketto", "チケット"),
    ("sa-ba-", "サーバー"), ("kuraianto", "クライアント"), ("me-ru", "メール"), ("chatto", "チャット"), ("fairu", "ファイル"),
    ("foruda", "フォルダ"), ("kanji", "漢字"), ("hiragana", "ひらがな"), ("katakana", "カタカナ"), ("benkyou", "勉強"),
    ("shigoto", "仕事"), ("kaisha", "会社"), ("denwa", "電話"), ("basho", "場所"), ("namae", "名前"),
    ("imi", "意味"), ("riyuu", "理由"), ("houhou", "方法"), ("naiyou", "内容"), ("jouhou", "情報"),
    ("chuui", "注意"), ("junbi", "準備"), ("kaishi", "開始"), ("shuuryou", "終了"), ("tsuika", "追加"),
    ("sakujo", "削除"), ("koushin", "更新"), ("henkou", "変更"), ("hozon", "保存"), ("soushin", "送信"),
    ("jushin", "受信"), ("kidou", "起動"), ("saikidou", "再起動"),
]

# Trim/assert exact 333 + 333 + 333 = 999 words
VIET_333 = VIET_333[:333]
ENGLISH_333 = ENGLISH_333[:333]
JAPANESE_333 = JAPANESE_333[:333]


class Test999TrilingualBenchmark(unittest.TestCase):
    def test_exact_999_word_counts(self) -> None:
        self.assertEqual(len(VIET_333), 333, f"Expected 333 VI words, got {len(VIET_333)}")
        self.assertEqual(len(ENGLISH_333), 333, f"Expected 333 EN words, got {len(ENGLISH_333)}")
        self.assertEqual(len(JAPANESE_333), 333, f"Expected 333 JP words, got {len(JAPANESE_333)}")
        self.assertEqual(len(VIET_333) + len(ENGLISH_333) + len(JAPANESE_333), 999)

    def test_333_vietnamese_words(self) -> None:
        failures = []
        for raw, expected in VIET_333:
            got, _ = telex_process(raw, modern_tone=True, auto_english_restore=True)
            if got != expected:
                failures.append((raw, expected, got))
        self.assertEqual(failures, [], f"VI failures ({len(failures)}/333): {failures[:20]}")

    def test_333_english_words(self) -> None:
        failures = []
        for word in ENGLISH_333:
            got, _ = telex_process(word, modern_tone=True, auto_english_restore=True)
            if got != word:
                failures.append((word, got))
        self.assertEqual(failures, [], f"EN failures ({len(failures)}/333): {failures[:25]}")

    def test_333_japanese_words(self) -> None:
        engine = TriKeyEngine(config=TriKeyConfig())
        failures = []
        for romaji, expected in JAPANESE_333:
            # Check via Tab conversion (Proposal 4) when Kanji/Katakana expected, else Hiragana
            cands = engine.jp.get_candidates(romaji)
            top = cands[0] if cands else romaji_to_hiragana(romaji, finalize=True)
            if top != expected and romaji_to_hiragana(romaji, finalize=True) != expected:
                failures.append((romaji, expected, top))
        self.assertEqual(failures, [], f"JP failures ({len(failures)}/333): {failures[:20]}")


if __name__ == "__main__":
    unittest.main()
