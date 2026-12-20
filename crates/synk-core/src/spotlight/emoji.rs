//! Bộ biểu tượng cảm xúc (emoji) tĩnh của Spotlight + so khớp `:từkhoá`.
//! Danh sách tự biên soạn (~230 mục thông dụng) kèm từ khoá tiếng Anh và tiếng Việt không dấu.
//! Chỉ kích hoạt khi truy vấn bắt đầu bằng `:` và có ít nhất một ký tự sau đó; `:` đứng một mình
//! hoặc từ khoá lạ trả về rỗng để không ảnh hưởng truy vấn thường (giờ, URL, đường dẫn ổ C:).

use std::sync::LazyLock;

use super::matcher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emoji {
    pub ch: &'static str,
    pub keys: &'static [&'static str],
}

macro_rules! e {
    ($ch:expr, [$($k:expr),+ $(,)?]) => {
        Emoji { ch: $ch, keys: &[$($k),+] }
    };
}

/// Danh sách biểu tượng cảm xúc: mặt cười, cử chỉ, trái tim, đồ vật, thiên nhiên, đồ ăn, du lịch, ký hiệu.
pub const EMOJIS: &[Emoji] = &[
    // ----- mặt cười
    e!("😀", ["grin", "cuoi", "smile", "vui"]),
    e!("😃", ["smiley", "cuoi to", "happy", "vui ve"]),
    e!("😄", ["smile", "cuoi", "happy", "vui"]),
    e!("😁", ["grin", "cuoi toe", "beaming"]),
    e!("😆", ["laugh", "cuoi lon", "haha"]),
    e!("😅", ["sweat smile", "cuoi mo hoi", "hot"]),
    e!("🤣", ["rofl", "cuoi lan", "lol", "funny"]),
    e!("😂", ["joy", "cuoi", "tears", "khoc cuoi", "lol"]),
    e!("🙂", ["slight smile", "cuoi nhe", "ok"]),
    e!("🙃", ["upside down", "nguoc", "cuoi nguoc"]),
    e!("😉", ["wink", "nhay mat", "day mat"]),
    e!("😊", ["blush", "cuoi e", "happy", "vui"]),
    e!("😇", ["angel", "thien than", "innocent"]),
    e!("🥰", ["smiling face hearts", "yeu thuong", "cuoi yeu", "love"]),
    e!("😍", ["heart eyes", "mat trai tim", "yeu", "thich"]),
    e!("🤩", ["star struck", "sao", "choang", "wow"]),
    e!("😘", ["kiss", "hon", "thom"]),
    e!("😗", ["kissing", "hon nhe"]),
    e!("😚", ["kiss closed eyes", "hon"]),
    e!("😙", ["kiss smile", "hon"]),
    e!("😋", ["yummy", "ngon", "thom", "an ngon"]),
    e!("😛", ["tongue", "le luoi", "treu"]),
    e!("😜", ["wink tongue", "nhay mat le luoi", "treu"]),
    e!("🤪", ["zany", "dien", "kho qua"]),
    e!("🤨", ["raised eyebrow", "nghi ngo", "hoi"]),
    e!("🧐", ["monocle", "kinh", "cham chi"]),
    e!("🤓", ["nerd", "mo", "hoc gioi"]),
    e!("😎", ["cool", "sung", "ngau"]),
    e!("🥳", ["party", "tiec", "chuc mung"]),
    e!("😏", ["smirk", "cuoi khay", "gian"]),
    e!("😒", ["unamused", "chan", "bu"]),
    e!("😞", ["disappointed", "that vong", "buon"]),
    e!("😔", ["sad", "buon", "tram tu"]),
    e!("😟", ["worried", "lo lang"]),
    e!("😕", ["confused", "kho hieu"]),
    e!("🙁", ["frown", "buon", "khong vui"]),
    e!("😣", ["persevere", "co gang", "kho"]),
    e!("😖", ["confounded", "boi roi"]),
    e!("😫", ["tired", "met", "kiet suc"]),
    e!("😩", ["weary", "met moi"]),
    e!("🥺", ["pleading", "long", "cau xin", "trui"]),
    e!("😢", ["cry", "khoc", "buon"]),
    e!("😭", ["sob", "khoc lon", "nuc no"]),
    e!("😤", ["triumph", "hung", "gian", "tho phao"]),
    e!("😠", ["angry", "tuc", "gian"]),
    e!("😡", ["rage", "gian du", "tuc"]),
    e!("🤬", ["cursing", "chui", "tuc"]),
    e!("😱", ["scream", "so hai", "hoang"]),
    e!("😨", ["fearful", "so", "lo"]),
    e!("😰", ["anxious", "hoi hop", "lo"]),
    e!("😥", ["sad sweat", "buon", "tho dai"]),
    e!("😓", ["downcast", "mo hoi", "met"]),
    e!("🤗", ["hug", "om", "om ap"]),
    e!("🤔", ["thinking", "suy nghi", "nghi"]),
    e!("🤭", ["hand over mouth", "che mieng", "oh"]),
    e!("🫢", ["gasp", "bat ngo", "che mieng"]),
    e!("🤫", ["shush", "im lang", "suyt"]),
    e!("😶", ["no mouth", "im", "khong noi"]),
    e!("😐", ["neutral", "trung lap", "binh thuong"]),
    e!("😑", ["expressionless", "vo cam"]),
    e!("😬", ["grimace", "nhan mat", "ngai"]),
    e!("🙄", ["roll eyes", "troc mat", "chan"]),
    e!("😯", ["hushed", "ngac nhien"]),
    e!("😲", ["astonished", "so", "nga nguoi"]),
    e!("🥱", ["yawn", "ngap", "buon ngu"]),
    e!("😴", ["sleeping", "ngu", "buon ngu"]),
    e!("🤤", ["drool", "chay nuoc mieng", "them"]),
    e!("😷", ["mask", "khau trang", "benh"]),
    e!("🤒", ["sick", "om", "sot"]),
    e!("🤕", ["hurt", "dau", "bi thuong"]),
    e!("🤢", ["nauseated", "buon non", "te"]),
    e!("🤮", ["vomit", "non", "te"]),
    e!("🥵", ["hot", "nong", "nuc"]),
    e!("🥶", ["cold", "lanh", "dong"]),
    e!("🤯", ["exploding head", "no dau", "soc"]),
    e!("🤠", ["cowboy", "cao boi"]),
    e!("🥸", ["disguise", "gia trang", "kinh"]),
    e!("😈", ["devil", "ac quy", "tinh nghich"]),
    e!("👿", ["angry devil", "quy du"]),
    e!("👻", ["ghost", "ma", "halloween"]),
    e!("💀", ["skull", "dau lau", "chet"]),
    e!("👽", ["alien", "nguoi ngoai hanh tinh"]),
    e!("🤖", ["robot", "may moc", "bot"]),
    e!("🎃", ["pumpkin", "bi ngo", "halloween"]),
    e!("😺", ["cat grin", "meo cuoi"]),
    e!("😸", ["cat smile", "meo vui"]),
    e!("😹", ["cat tears", "meo khoc cuoi"]),
    e!("😻", ["cat heart", "meo yeu"]),
    e!("😼", ["cat smirk", "meo khay"]),
    e!("😽", ["cat kiss", "meo hon"]),
    e!("🙀", ["cat scream", "meo so"]),
    e!("😿", ["cat cry", "meo khoc"]),
    e!("😾", ["cat angry", "meo gian"]),
    // ----- cử chỉ & người
    e!("👋", ["wave", "vay tay", "xin chao", "hello", "hi"]),
    e!("🤚", ["raised hand", "giơ tay", "dung lai"]),
    e!("🖐️", ["hand", "ban tay", "nam ngon"]),
    e!("✋", ["stop", "dung", "ban tay"]),
    e!("🖖", ["vulcan", "chao kieu"]),
    e!("👌", ["ok", "tot", "dong y"]),
    e!("🤌", ["pinched", "chum tay", "ngon"]),
    e!("🤏", ["pinch", "mot chut", "nho"]),
    e!("✌️", ["victory", "peace", "chiến thắng", "so 2"]),
    e!("🤞", ["fingers crossed", "cau may", "chuc may"]),
    e!("🤟", ["love you", "yeu ban"]),
    e!("🤘", ["rock", "rock on"]),
    e!("🤙", ["call me", "goi toi", "alo"]),
    e!("👈", ["point left", "trai", "chi trai"]),
    e!("👉", ["point right", "phai", "chi phai"]),
    e!("👆", ["point up", "len", "chi len"]),
    e!("👇", ["point down", "xuong", "chi xuong"]),
    e!("☝️", ["index up", "so 1", "mot"]),
    e!("👍", ["thumbs up", "like", "tot", "dong y", "thich"]),
    e!("👎", ["thumbs down", "dislike", "che", "khong thich"]),
    e!("✊", ["fist", "nam dam", "quyet tam"]),
    e!("👊", ["punch", "dam", "bump"]),
    e!("🤛", ["fist left", "dam trai"]),
    e!("🤜", ["fist right", "dam phai"]),
    e!("👏", ["clap", "vo tay", "hoan ho"]),
    e!("🙌", ["raise hands", "hooray", "tung ho"]),
    e!("👐", ["open hands", "mo tay"]),
    e!("🤲", ["palms up", "cau nguyen", "xa tay"]),
    e!("🤝", ["handshake", "bat tay", "hop tac"]),
    e!("🙏", ["pray", "thanks", "cam on", "lam on", "cau nguyen"]),
    e!("✍️", ["writing", "viet", "but"]),
    e!("💪", ["muscle", "manh me", "co bap", "co gang"]),
    e!("🦾", ["mechanical arm", "tay may"]),
    e!("👀", ["eyes", "mat", "nhin", "xem"]),
    e!("👁️", ["eye", "con mat"]),
    e!("👂", ["ear", "tai", "nghe"]),
    e!("👃", ["nose", "mui", "ngui"]),
    e!("🧠", ["brain", "nao", "thong minh"]),
    e!("🫀", ["heart organ", "tim"]),
    e!("🦴", ["bone", "xuong"]),
    e!("👶", ["baby", "em be", "tre con"]),
    e!("🧒", ["child", "tre em"]),
    e!("👦", ["boy", "con trai"]),
    e!("👧", ["girl", "con gai"]),
    e!("🧑", ["person", "nguoi"]),
    e!("👨", ["man", "dan ong", "nam"]),
    e!("👩", ["woman", "phu nu", "nu"]),
    e!("🧓", ["older person", "nguoi gia"]),
    e!("👮", ["police", "cong an", "canh sat"]),
    e!("👷", ["worker", "cong nhan", "xay dung"]),
    e!("💂", ["guard", "ve si"]),
    e!("🕵️", ["detective", "tham tu", "dieu tra"]),
    e!("👨‍💻", ["programmer", "developer", "lap trinh", "coder", "dev"]),
    e!("👩‍💻", ["woman programmer", "nu lap trinh"]),
    e!("🧑‍🏫", ["teacher", "giao vien", "thay"]),
    e!("🧑‍🍳", ["chef", "dau bep", "nau an"]),
    e!("🧑‍⚕️", ["doctor", "bac si"]),
    e!("🧑‍🚀", ["astronaut", "phi hanh gia"]),
    e!("🕺", ["dancer", "nhay", "khieu vu"]),
    e!("💃", ["flamenco", "mua", "nhay"]),
    e!("🤷", ["shrug", "khong biet", "sao cung duoc"]),
    e!("🤦", ["facepalm", "vo tran", "bat luc"]),
    e!("🙋", ["raising hand", "giơ tay", "toi"]),
    e!("🙆", ["ok person", "dong y"]),
    e!("🙅", ["no", "khong", "tu choi"]),
    e!("💁", ["info", "thong tin", "huong dan"]),
    e!("🧘", ["meditate", "thien", "yen tinh"]),
    e!("🗣️", ["speaking", "noi", "speak"]),
    e!("👤", ["bust", "nguoi dung", "tai khoan"]),
    e!("👥", ["users", "nhom", "nhieu nguoi"]),
    // ----- trái tim & cảm xúc
    e!("❤️", ["heart", "trai tim", "yeu", "thuong", "red heart"]),
    e!("🧡", ["orange heart", "trai tim cam"]),
    e!("💛", ["yellow heart", "trai tim vang"]),
    e!("💚", ["green heart", "trai tim xanh la"]),
    e!("💙", ["blue heart", "trai tim xanh"]),
    e!("💜", ["purple heart", "trai tim tim"]),
    e!("🖤", ["black heart", "trai tim den"]),
    e!("🤍", ["white heart", "trai tim trang"]),
    e!("🤎", ["brown heart", "trai tim nau"]),
    e!("💔", ["broken heart", "tim vo", "tan vo"]),
    e!("❣️", ["heart exclamation", "tim than"]),
    e!("💕", ["two hearts", "hai trai tim", "yeu"]),
    e!("💞", ["revolving hearts", "tim xoay"]),
    e!("💓", ["beating heart", "tim dap"]),
    e!("💗", ["growing heart", "tim lon"]),
    e!("💖", ["sparkling heart", "tim lap lanh"]),
    e!("💘", ["cupid", "mũi ten tinh yeu"]),
    e!("💝", ["gift heart", "tim qua"]),
    e!("💟", ["heart decoration", "trang tri tim"]),
    e!("💋", ["kiss mark", "dau hon", "nut hon"]),
    e!("💯", ["100", "tuyet voi", "hoan hao", "full"]),
    e!("💢", ["anger", "tuc gian", "no"]),
    e!("💥", ["boom", "no", "collision"]),
    e!("💫", ["dizzy", "chong mat", "sao"]),
    e!("💦", ["sweat drops", "mo hoi", "nuoc"]),
    e!("💨", ["dash", "chay nhanh", "gio"]),
    e!("🌟", ["glowing star", "sao sang", "toa sang"]),
    e!("⭐", ["star", "ngoi sao", "sao", "yeu thich"]),
    e!("✨", ["sparkles", "lap lanh", "dep", "moi"]),
    e!("⚡", ["zap", "lightning", "set", "nhanh", "dien"]),
    e!("🔥", ["fire", "lua", "hot", "chay", "trend"]),
    e!("🌈", ["rainbow", "cau vong"]),
    e!("☀️", ["sun", "mat troi", "nang"]),
    e!("🌤️", ["sun cloud", "nang nhe"]),
    e!("⛅", ["partly cloudy", "may"]),
    e!("☁️", ["cloud", "may"]),
    e!("🌧️", ["rain", "mua"]),
    e!("⛈️", ["thunderstorm", "dong mua"]),
    e!("❄️", ["snowflake", "tuyet", "lanh"]),
    e!("⛄", ["snowman", "nguoi tuyet"]),
    e!("🌊", ["wave", "song bien", "bien"]),
    e!("🌪️", ["tornado", "loc xoay"]),
    e!("🌙", ["moon", "mat trang", "dem"]),
    e!("🌕", ["full moon", "trang tron"]),
    e!("🌑", ["new moon", "trang non"]),
    e!("🌞", ["sun face", "mat troi cuoi"]),
    // ----- đồ ăn & thức uống
    e!("🍎", ["apple", "tao", "trai tao"]),
    e!("🍌", ["banana", "chuoi"]),
    e!("🍇", ["grapes", "nho"]),
    e!("🍓", ["strawberry", "dau tay"]),
    e!("🍉", ["watermelon", "dua hau"]),
    e!("🍊", ["orange", "cam"]),
    e!("🍋", ["lemon", "chanh"]),
    e!("🍍", ["pineapple", "dua"]),
    e!("🥭", ["mango", "xoai"]),
    e!("🥥", ["coconut", "dua"]),
    e!("🥑", ["avocado", "bo"]),
    e!("🍅", ["tomato", "ca chua"]),
    e!("🥕", ["carrot", "ca rot"]),
    e!("🌽", ["corn", "bap"]),
    e!("🌶️", ["chili", "ot", "cay"]),
    e!("🥒", ["cucumber", "dua leo"]),
    e!("🍄", ["mushroom", "nam"]),
    e!("🥜", ["peanut", "dau phong"]),
    e!("🍞", ["bread", "banh mi"]),
    e!("🥖", ["baguette", "banh mi phap"]),
    e!("🥐", ["croissant", "banh"]),
    e!("🧀", ["cheese", "pho mai"]),
    e!("🥚", ["egg", "trung"]),
    e!("🍳", ["cooking", "chien trung", "nau an"]),
    e!("🥓", ["bacon", "thit xong khoi"]),
    e!("🍔", ["burger", "hamburger"]),
    e!("🍟", ["fries", "khoai tay chien"]),
    e!("🍕", ["pizza", "banh pizza"]),
    e!("🌭", ["hotdog", "banh mi xuc xich"]),
    e!("🥪", ["sandwich", "banh mi kep"]),
    e!("🌮", ["taco"]),
    e!("🍜", ["noodles", "mi", "pho", "ramen"]),
    e!("🍲", ["stew", "canh", "lau"]),
    e!("🍚", ["rice", "com"]),
    e!("🍛", ["curry", "ca ri"]),
    e!("🍣", ["sushi"]),
    e!("🍤", ["shrimp", "tom"]),
    e!("🥟", ["dumpling", "banh bao", "ha cao"]),
    e!("🍦", ["ice cream", "kem"]),
    e!("🍰", ["cake", "banh ngot"]),
    e!("🎂", ["birthday cake", "banh sinh nhat"]),
    e!("🍫", ["chocolate", "so co la"]),
    e!("🍬", ["candy", "keo"]),
    e!("🍭", ["lollipop", "keo mua"]),
    e!("🍯", ["honey", "mat ong"]),
    e!("☕", ["coffee", "ca phe", "cafe"]),
    e!("🍵", ["tea", "tra"]),
    e!("🧋", ["bubble tea", "tra sua"]),
    e!("🥤", ["soda", "nuoc ngot"]),
    e!("🍺", ["beer", "bia"]),
    e!("🍻", ["cheers", "cang li", "zo"]),
    e!("🍷", ["wine", "ruou vang"]),
    e!("🥂", ["champagne", "chuc mung"]),
    // ----- đồ vật & công việc
    e!("💻", ["laptop", "may tinh", "computer"]),
    e!("🖥️", ["desktop", "man hinh"]),
    e!("⌨️", ["keyboard", "ban phim"]),
    e!("🖱️", ["mouse", "chuot"]),
    e!("🖨️", ["printer", "may in"]),
    e!("📱", ["phone", "dien thoai", "mobile"]),
    e!("☎️", ["telephone", "dien thoai ban"]),
    e!("📷", ["camera", "may anh", "chup"]),
    e!("📸", ["camera flash", "chup anh"]),
    e!("🎥", ["movie camera", "quay phim", "video"]),
    e!("📺", ["tv", "tivi"]),
    e!("🎧", ["headphones", "tai nghe"]),
    e!("🎤", ["microphone", "mic", "hat"]),
    e!("🎵", ["music", "nhac"]),
    e!("🎶", ["music notes", "nhac"]),
    e!("🔔", ["bell", "chuong", "thong bao"]),
    e!("🔕", ["mute", "tat chuong", "im"]),
    e!("📌", ["pin", "ghim"]),
    e!("📎", ["paperclip", "kep giay"]),
    e!("📝", ["memo", "ghi chu", "note"]),
    e!("📄", ["document", "tai lieu", "file"]),
    e!("📁", ["folder", "thu muc"]),
    e!("📂", ["open folder", "mo thu muc"]),
    e!("📅", ["calendar", "lich"]),
    e!("📆", ["calendar", "lich"]),
    e!("⏰", ["alarm clock", "bao thuc"]),
    e!("⏳", ["hourglass", "dong ho cat"]),
    e!("⌛", ["hourglass done", "het gio"]),
    e!("🔒", ["lock", "khoa"]),
    e!("🔓", ["unlock", "mo khoa"]),
    e!("🔑", ["key", "chia khoa"]),
    e!("🗝️", ["old key", "chia khoa"]),
    e!("🔨", ["hammer", "bua"]),
    e!("🛠️", ["tools", "cong cu", "sua"]),
    e!("🔧", ["wrench", "co le"]),
    e!("🔩", ["nut and bolt", "oc vit"]),
    e!("⚙️", ["gear", "cai dat", "settings", "banh rang"]),
    e!("💡", ["bulb", "bong den", "y tuong"]),
    e!("🔋", ["battery", "pin"]),
    e!("🔌", ["plug", "phich cam", "dien"]),
    e!("💰", ["money bag", "tien", "tui tien"]),
    e!("💵", ["dollar", "tien", "do la"]),
    e!("💳", ["credit card", "the tin dung"]),
    e!("🛒", ["shopping cart", "mua sam", "gio hang"]),
    e!("🎁", ["gift", "qua", "qua tang"]),
    e!("🏆", ["trophy", "cup", "giai thuong"]),
    e!("🥇", ["gold medal", "huy chuong vang"]),
    e!("🎯", ["target", "muc tieu", "chinh xac"]),
    e!("🎮", ["gamepad", "choi game", "game"]),
    e!("🕹️", ["joystick", "game"]),
    e!("🎲", ["dice", "xuc xac"]),
    e!("📦", ["package", "hop", "dong hang"]),
    e!("📫", ["mailbox", "hom thu"]),
    e!("✉️", ["email", "thu", "mail"]),
    e!("📧", ["email", "thu dien tu"]),
    e!("💬", ["message", "tin nhan", "chat"]),
    e!("💭", ["thought", "suy nghi"]),
    e!("🔗", ["link", "lien ket"]),
    e!("📊", ["chart", "bieu do"]),
    e!("📈", ["chart up", "tang"]),
    e!("📉", ["chart down", "giam"]),
    e!("🗂️", ["dividers", "phan loai"]),
    e!("🗑️", ["trash", "thung rac", "xoa"]),
    e!("🧹", ["broom", "quét nhà", "don dep"]),
    e!("🔍", ["search", "tim kiem", "kinh lup"]),
    e!("🔎", ["magnifier", "tim kiem"]),
    e!("🔊", ["speaker", "am thanh", "loa"]),
    e!("🔇", ["muted speaker", "tat tieng"]),
    e!("📢", ["loudspeaker", "thong bao", "loa"]),
    e!("📍", ["round pin", "vi tri"]),
    e!("🧭", ["compass", "la ban"]),
    // ----- phương tiện & du lịch
    e!("🚗", ["car", "o to", "xe hoi"]),
    e!("🚕", ["taxi", "xe taxi"]),
    e!("🚌", ["bus", "xe buyt"]),
    e!("🏍️", ["motorcycle", "xe may"]),
    e!("🚲", ["bicycle", "xe dap"]),
    e!("✈️", ["airplane", "may bay", "bay"]),
    e!("🚀", ["rocket", "ten lua", "phong nhanh"]),
    e!("🚁", ["helicopter", "truc thang"]),
    e!("🚂", ["train", "tau hoa"]),
    e!("🚢", ["ship", "tau thuy"]),
    e!("⛵", ["sailboat", "thuyen buom"]),
    e!("🗺️", ["map", "ban do"]),
    e!("🏠", ["house", "nha", "nha rieng"]),
    e!("🏢", ["office", "van phong", "cong ty"]),
    e!("🏫", ["school", "truong hoc"]),
    e!("🏥", ["hospital", "benh vien"]),
    e!("🏦", ["bank", "ngan hang"]),
    e!("🏭", ["factory", "nha may"]),
    e!("🏝️", ["island", "dao"]),
    e!("🏔️", ["mountain", "nui"]),
    e!("🏖️", ["beach", "bai bien"]),
    e!("🌃", ["night city", "thanh pho dem"]),
    e!("🌍", ["earth", "trai dat", "the gioi"]),
    // ----- động vật & thiên nhiên
    e!("🐶", ["dog", "cho", "cun"]),
    e!("🐱", ["cat", "meo"]),
    e!("🐭", ["mouse", "chuot"]),
    e!("🐹", ["hamster", "chuot hamster"]),
    e!("🐰", ["rabbit", "tho"]),
    e!("🦊", ["fox", "cao"]),
    e!("🐻", ["bear", "gau"]),
    e!("🐼", ["panda", "gau truc"]),
    e!("🐨", ["koala"]),
    e!("🐯", ["tiger", "ho"]),
    e!("🦁", ["lion", "su tu"]),
    e!("🐮", ["cow", "bo"]),
    e!("🐷", ["pig", "heo"]),
    e!("🐸", ["frog", "ech"]),
    e!("🐵", ["monkey", "khi"]),
    e!("🐔", ["chicken", "ga"]),
    e!("🐧", ["penguin", "chim canh cut"]),
    e!("🐦", ["bird", "chim"]),
    e!("🦅", ["eagle", "dai bang"]),
    e!("🦆", ["duck", "vit"]),
    e!("🦉", ["owl", "cu"]),
    e!("🐝", ["bee", "ong"]),
    e!("🦋", ["butterfly", "buom"]),
    e!("🐌", ["snail", "oc sen"]),
    e!("🐞", ["ladybug", "bo rua"]),
    e!("🐜", ["ant", "kien"]),
    e!("🐢", ["turtle", "rua"]),
    e!("🐍", ["snake", "ran"]),
    e!("🐙", ["octopus", "bach tuoc"]),
    e!("🦀", ["crab", "cua"]),
    e!("🐟", ["fish", "ca"]),
    e!("🐬", ["dolphin", "ca heo"]),
    e!("🐳", ["whale", "ca voi"]),
    e!("🦈", ["shark", "ca map"]),
    e!("🐊", ["crocodile", "ca sau"]),
    e!("🦖", ["dinosaur", "khung long"]),
    e!("🌸", ["cherry blossom", "hoa anh dao"]),
    e!("🌹", ["rose", "hoa hong"]),
    e!("🌻", ["sunflower", "hoa huong duong"]),
    e!("🌷", ["tulip", "hoa tulip"]),
    e!("🌼", ["blossom", "hoa"]),
    e!("🌺", ["hibiscus", "hoa"]),
    e!("🌿", ["herb", "la cay", "cay"]),
    e!("🍀", ["four leaf clover", "co bon la", "may man"]),
    e!("🌲", ["evergreen", "cay thong"]),
    e!("🌳", ["tree", "cay"]),
    e!("🌴", ["palm tree", "cay dua"]),
    e!("🌵", ["cactus", "xuong rong"]),
    e!("🍁", ["maple leaf", "la phong"]),
    e!("🍂", ["fallen leaf", "la rung"]),
    // ----- ký hiệu & dấu
    e!("✅", ["check", "tick", "xong", "dong y", "hoan thanh"]),
    e!("❌", ["cross", "x", "sai", "sai roi"]),
    e!("❎", ["cross mark", "sai"]),
    e!("⭕", ["circle", "vong tron", "dung"]),
    e!("❗", ["exclamation", "chu y", "quan trong"]),
    e!("❓", ["question", "hoi", "cau hoi"]),
    e!("❕", ["exclamation white", "chu y"]),
    e!("⚠️", ["warning", "canh bao", "nguy hiem"]),
    e!("🚫", ["no entry", "cam", "khong duoc"]),
    e!("♻️", ["recycle", "tai che"]),
    e!("➕", ["plus", "cong", "them"]),
    e!("➖", ["minus", "tru", "bot"]),
    e!("✖️", ["multiply", "nhan"]),
    e!("➗", ["divide", "chia"]),
    e!("🟰", ["equals", "bang"]),
    e!("🔴", ["red circle", "do"]),
    e!("🟠", ["orange circle", "cam"]),
    e!("🟡", ["yellow circle", "vang"]),
    e!("🟢", ["green circle", "xanh la"]),
    e!("🔵", ["blue circle", "xanh duong"]),
    e!("🟣", ["purple circle", "tim"]),
    e!("⚫", ["black circle", "den"]),
    e!("⚪", ["white circle", "trang"]),
    e!("🔺", ["triangle up", "tam giac len"]),
    e!("🔻", ["triangle down", "tam giac xuong"]),
    e!("➡️", ["arrow right", "mũi ten phai", "tiep"]),
    e!("⬅️", ["arrow left", "mũi ten trai", "lui"]),
    e!("⬆️", ["arrow up", "len"]),
    e!("⬇️", ["arrow down", "xuong"]),
    e!("🔄", ["refresh", "tai lai", "lam moi"]),
    e!("🆗", ["ok button", "ok"]),
    e!("🆕", ["new", "moi"]),
    e!("🆘", ["sos", "cuu"]),
    e!("🔤", ["abc", "chu cai"]),
    e!("🔢", ["1234", "so"]),
    e!("🕐", ["clock", "dong ho", "gio"]),
    e!("©️", ["copyright", "ban quyen"]),
    e!("®️", ["registered", "dang ky"]),
    e!("™️", ["trademark", "thuong hieu"]),
    e!("💲", ["dollar sign", "gia", "tien"]),
    e!("💱", ["currency exchange", "ty gia"]),
    e!("♾️", ["infinity", "vo cuc"]),
    e!("🎉", ["tada", "party", "chuc mung", "vui"]),
    e!("🎊", ["confetti", "chuc mung"]),
    e!("🎈", ["balloon", "bong bay"]),
    e!("🎓", ["graduation", "tot nghiep", "hoc"]),
    e!("📚", ["books", "sach", "hoc"]),
    e!("🧪", ["test tube", "thi nghiem", "test"]),
    e!("🔬", ["microscope", "kinh hien vi"]),
    e!("🧰", ["toolbox", "hop do nghe"]),
    e!("🧲", ["magnet", "nam cham"]),
    e!("🛡️", ["shield", "bao ve", "an toan"]),
    e!("🧩", ["puzzle", "ghep hinh"]),
];

/// Phần sau dấu `:` của truy vấn emoji (đã trim). `None` nếu không bắt đầu bằng `:` hoặc rỗng.
pub fn parse_colon_query(raw: &str) -> Option<&str> {
    let q = raw.trim_start();
    let rest = q.strip_prefix(':')?;
    let q = rest.trim();
    if q.is_empty() || q.chars().count() > 64 {
        return None;
    }
    Some(q)
}

fn fold_str(s: &str) -> String {
    let f: String = matcher::fold(s).into_iter().collect();
    f.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn score_key(q: &str, key: &str) -> Option<i32> {
    if q.is_empty() || key.is_empty() {
        return None;
    }
    if key == q {
        return Some(5000);
    }
    if key.starts_with(q) {
        return Some(3200 - (key.chars().count().saturating_sub(q.chars().count()) as i32).min(300));
    }
    // đầu từ trong từ khoá nhiều chữ
    if key.split(' ').any(|w| w.starts_with(q)) {
        return Some(2200);
    }
    if key.contains(q) {
        return Some(1000 - (key.chars().count() as i32).min(100));
    }
    None
}

/// Từ khoá đã bỏ dấu/viết thường của toàn bộ bảng, tính một lần (cùng thứ tự với `EMOJIS`).
static FOLDED_KEYS: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| EMOJIS.iter().map(|e| e.keys.iter().map(|k| fold_str(k)).collect()).collect());

/// Tìm emoji theo từ khoá `:...` (đã bỏ dấu, không phân biệt hoa thường).
/// Xếp hạng: khớp đúng từ khoá > đầu từ khoá > đầu từ > chuỗi con; giữ thứ tự bảng khi hoà.
pub fn search(query: &str, limit: usize) -> Vec<(&'static Emoji, i32)> {
    let fq = fold_str(query);
    if fq.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, &'static Emoji, i32)> = Vec::new();
    for (idx, keys) in FOLDED_KEYS.iter().enumerate() {
        let e = &EMOJIS[idx];
        let mut best: Option<i32> = None;
        for key in keys {
            if let Some(s) = score_key(&fq, key) {
                best = Some(best.map_or(s, |b| b.max(s)));
            }
        }
        if let Some(s) = best {
            scored.push((idx, e, s));
        }
    }
    scored.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    scored.into_iter().take(limit).map(|(_, e, s)| (e, s)).collect()
}

/// Gợi ý tên gọi ngắn để hiện trên dòng kết quả.
pub fn alias_preview(e: &Emoji, max_keys: usize) -> String {
    e.keys.iter().take(max_keys).copied().collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn list_is_curated_unique_and_non_empty() {
        assert!(EMOJIS.len() >= 200, "cần ~200-400 emoji, hiện có {}", EMOJIS.len());
        let mut seen = HashSet::new();
        for e in EMOJIS {
            assert!(!e.ch.is_empty(), "emoji rỗng");
            assert!(!e.keys.is_empty(), "{} thiếu từ khoá", e.ch);
            assert!(seen.insert(e.ch), "trùng emoji {}", e.ch);
            let mut keys = HashSet::new();
            for k in e.keys {
                let f = fold_str(k);
                assert!(!f.is_empty(), "{} có từ khoá rỗng", e.ch);
                assert!(keys.insert(f), "{} trùng từ khoá {}", e.ch, k);
            }
        }
    }

    #[test]
    fn colon_parsing_avoids_normal_queries() {
        assert_eq!(parse_colon_query(":smile"), Some("smile"));
        assert_eq!(parse_colon_query("  :trai tim "), Some("trai tim"));
        assert_eq!(parse_colon_query(":"), None);
        assert_eq!(parse_colon_query(":   "), None);
        assert_eq!(parse_colon_query("10:30"), None);
        assert_eq!(parse_colon_query("C:\\Users"), None);
        assert_eq!(parse_colon_query("https://a.com"), None);
        assert_eq!(parse_colon_query("smile"), None);
    }

    #[test]
    fn ranking_exact_then_prefix_and_fold() {
        let r = search("smile", 8);
        assert_eq!(r[0].0.ch, "😀");
        assert!(r[0].1 >= 5000);
        // bỏ dấu + hoa thường
        let r = search("TRÁI TIM", 8);
        assert!(r.iter().any(|(e, _)| e.ch == "❤️"));
        let r = search("cuoi", 8);
        assert_eq!(r[0].0.ch, "😀");
        assert!(r.len() <= 8);
        assert!(search("zzzzkhongco", 8).is_empty());
        assert!(search("", 8).is_empty());
        // nhiều từ: khớp cả cụm đầu từ
        assert!(search("trai tim", 8).iter().any(|(e, _)| e.ch == "❤️"));
    }

    #[test]
    fn folded_keys_precomputed_matches_table() {
        assert_eq!(FOLDED_KEYS.len(), EMOJIS.len());
        for (e, keys) in EMOJIS.iter().zip(FOLDED_KEYS.iter()) {
            assert_eq!(keys.len(), e.keys.len());
            assert!(keys.iter().all(|k| !k.is_empty() && *k == fold_str(k)));
        }
    }

    #[test]
    fn aliases_preview_limits() {
        let e = &EMOJIS[0];
        let p = alias_preview(e, 2);
        assert_eq!(p.split(" · ").count(), 2.min(e.keys.len()));
    }
}
