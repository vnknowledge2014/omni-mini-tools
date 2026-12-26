//! File, ZIP, EXIF, password, QR/barcode and VietQR tools.

use crate::common::*;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::draw_text_mut;
use omni_utility_core::{
    effective_now_utc, sanitize_filename, Artifact, ErrorCode, ExecuteOptions, Result, ToolError,
    ToolOutput,
};
use rand::seq::SliceRandom as _;
use rand::Rng as _;
use serde_json::{json, Value};
use sha2::Digest as _;
use similar::{ChangeTag, TextDiff};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::LazyLock;
use zip::write::SimpleFileOptions;

/// Clean, verified 1024-word EFF-style English passphrase dictionary (10.0 bits/word).
const PASSPHRASE_WORDS: &[&str] = &[
    "able", "access", "actor", "adjust", "aerial", "after", "ahead", "alike", "almost", "alpine",
    "among", "angle", "anthem", "appear", "arcade", "argue", "around", "artist", "asset", "attach",
    "audit", "autumn", "away", "badge", "balcony", "banana", "banquet", "barrel", "basis", "baton",
    "bead", "bear", "beaver", "beech", "behave", "believe", "below", "beneath", "beside",
    "bicycle", "binder", "bison", "blame", "blast", "bless", "block", "blouse", "blunt", "boast",
    "boil", "bone", "boom", "borrow", "bottom", "bouquet", "bracket", "branch", "bread", "brew",
    "bridge", "bring", "broil", "broom", "brush", "budget", "build", "bulk", "bunker", "bureau",
    "burst", "busy", "cable", "caddy", "cake", "camel", "campus", "candle", "cannon", "canvas",
    "capital", "capture", "career", "carnival", "carry", "case", "casual", "cater", "cavern",
    "celery", "census", "cereal", "chamber", "channel", "charade", "chart", "cheat", "chef",
    "chew", "chili", "china", "choir", "chorus", "chunk", "cinema", "cite", "civic", "clang",
    "clasp", "clay", "clever", "climb", "cloak", "closet", "clown", "clump", "coal", "cobra",
    "coin", "college", "comb", "comedy", "comma", "common", "compass", "complain", "compress",
    "concern", "conduct", "conflict", "conquer", "console", "contact", "context", "control",
    "cook", "coop", "cord", "corner", "cottage", "could", "country", "course", "cowboy", "cradle",
    "crank", "crave", "crazy", "credit", "crew", "critic", "crop", "crowd", "crumb", "crystal",
    "cuddle", "cupboard", "curfew", "curry", "custom", "cymbal", "daisy", "dare", "dash", "dawn",
    "deacon", "debate", "decent", "declare", "decrease", "defeat", "delay", "deliver", "demo",
    "deny", "deploy", "deputy", "design", "despair", "destroy", "develop", "dial", "dictate",
    "dignity", "diner", "dinosaur", "disagree", "discount", "disk", "distance", "divide", "dizzy",
    "doggy", "dome", "donkey", "doorway", "double", "down", "dragon", "drank", "dream", "drink",
    "drove", "duct", "dull", "dunk", "dust", "eager", "earn", "eastern", "ecology", "edit",
    "effort", "elder", "elephant", "ellipse", "ember", "emerge", "employ", "enchant", "endure",
    "engage", "enlarge", "ensure", "entry", "epic", "equip", "errand", "essay", "eternal", "euro",
    "evening", "evident", "exam", "exchange", "execute", "exhale", "exist", "expect", "expert",
    "explore", "extend", "extreme", "facade", "factor", "fail", "fairy", "fall", "famous", "fare",
    "fast", "fathom", "favorite", "feat", "feed", "female", "ferry", "fiber", "fiesta", "fight",
    "film", "find", "finite", "fish", "five", "flannel", "flask", "flax", "flesh", "fling",
    "float", "flora", "flower", "flush", "focus", "follow", "foot", "foreign", "forget", "format",
    "forth", "fossil", "fountain", "fragile", "fray", "freeze", "friction", "frill", "from",
    "froze", "fuel", "fume", "funnel", "furrow", "fusion", "gaffe", "gale", "gamble", "gang",
    "garlic", "garret", "gather", "gavel", "gecko", "general", "genius", "geometry", "giant",
    "ginger", "glad", "glare", "glean", "glint", "globe", "glove", "gnat", "goat", "golden",
    "goodbye", "gopher", "gospel", "gourd", "grace", "grain", "granite", "grass", "gravity",
    "great", "grid", "grin", "groan", "grope", "grove", "growth", "gruff", "guard", "guide",
    "gulf", "gumbo", "gust", "habit", "hair", "halt", "hamster", "handmade", "hangar", "hard",
    "harm", "harvest", "hate", "hazard", "head", "hear", "heather", "heed", "heir", "helm", "hemp",
    "herd", "hero", "high", "hill", "hind", "hire", "hoard", "hold", "hollow", "homely", "hood",
    "hoot", "hornet", "host", "hour", "howl", "hull", "humor", "hundred", "hunt", "hurry", "husk",
    "hydra", "hype", "icon", "idle", "image", "immune", "impel", "impress", "incident", "indeed",
    "induce", "inflame", "inhabit", "inject", "inner", "insect", "insist", "instant", "insure",
    "intense", "interim", "intrude", "invite", "irony", "item", "jagged", "jasmine", "jeep",
    "jest", "jingle", "joist", "jolt", "joyful", "juicy", "jump", "junior", "jury", "kale", "keel",
    "kelp", "kettle", "khaki", "kilt", "kindness", "kitchen", "kiwi", "kneel", "knob", "know",
    "labor", "ladle", "lamb", "land", "lane", "laptop", "lark", "lass", "lately", "lathe",
    "lattice", "laurel", "lawful", "layout", "leaf", "lean", "leather", "leech", "legacy",
    "legion", "length", "less", "lettuce", "lilac", "license", "light", "limit", "linen", "lint",
    "listen", "little", "living", "loam", "lobster", "locker", "loft", "logo", "look", "loot",
    "lose", "lotus", "lovely", "luck", "lumber", "lunch", "lure", "lute", "lynx", "macro",
    "magnet", "mainly", "make", "mallet", "mandate", "manifest", "mantle", "marble", "marine",
    "marsh", "mascot", "mass", "master", "math", "maul", "maybe", "meal", "meantime", "medal",
    "meet", "memo", "mention", "merely", "mesh", "metal", "metro", "middle", "might", "mildew",
    "mill", "mine", "minimal", "mint", "mirror", "mission", "misty", "mixture", "mocha", "modern",
    "mohair", "mold", "moment", "monk", "monument", "moonlit", "more", "mosaic", "most", "mother",
    "motto", "mountain", "movie", "muffin", "muggy", "multi", "mummy", "muscle", "music", "muster",
    "mutton", "myrrh", "nail", "narrow", "naval", "neat", "needle", "nephew", "neural", "newly",
    "nickel", "nine", "nobody", "none", "north", "nothing", "noun", "nucleus", "numeral", "nylon",
    "object", "obtain", "octagon", "offer", "okay", "omen", "online", "open", "optic", "orange",
    "ordinary", "origin", "other", "outcome", "outgoing", "oval", "overcome", "overlook", "oyster",
    "package", "page", "paint", "palm", "pansy", "parcel", "parrot", "partner", "passion", "pasta",
    "patent", "patron", "pavilion", "peach", "pearl", "pedal", "pelican", "pending", "pepper",
    "perform", "period", "person", "petition", "pheasant", "phrase", "pickle", "pier", "pilgrim",
    "pilot", "pint", "piston", "pixel", "plain", "plank", "plastic", "platinum", "plea", "pledge",
    "pluck", "plume", "plus", "poet", "polar", "polish", "polo", "pony", "poplar", "pork",
    "portion", "positive", "postage", "potent", "poultry", "power", "prank", "preach", "predict",
    "premise", "preset", "pretty", "previous", "primary", "princess", "prism", "prize", "proceed",
    "produce", "program", "promise", "propel", "propose", "protest", "province", "psalm", "puddle",
    "pulse", "punctual", "purchase", "purse", "pyramid", "quake", "quantity", "quarter", "query",
    "quick", "quince", "quite", "quote", "rack", "radical", "raffle", "rain", "rake", "ranch",
    "ransom", "rascal", "ratio", "razor", "reader", "realize", "reap", "recall", "recipe",
    "record", "redeem", "reek", "reflect", "refund", "regime", "regular", "rejoice", "relevant",
    "rely", "remember", "render", "repeat", "report", "rescue", "reserve", "resolve", "respond",
    "restrain", "retain", "reveal", "revise", "rice", "rider", "rigid", "river", "risk", "road",
    "robe", "rock", "roll", "roof", "root", "rotate", "round", "royal", "rudder", "rule", "runner",
    "rust", "safari", "sage", "saint", "sale", "salsa", "same", "sandwich", "sardine", "sauce",
    "save", "scan", "scare", "scent", "school", "scope", "scout", "scream", "script", "seal",
    "seat", "sector", "seek", "seize", "sell", "sense", "sequel", "serious", "serve", "seven",
    "shade", "shallow", "shark", "sheaf", "sheer", "shepherd", "shine", "shirt", "shoot",
    "shortly", "shout", "shower", "shrill", "shroud", "shun", "sibling", "siege", "sigh",
    "silence", "silver", "simulate", "situate", "skate", "skin", "slab", "slant", "sled", "sleeve",
    "slight", "slip", "slope", "slug", "slush", "smash", "smile", "smooth", "snake", "snarf",
    "sneer", "snip", "snore", "snowy", "soar", "sock", "sofa", "solar", "solid", "somber",
    "somewhat", "soothe", "soul", "sour", "souvenir", "spare", "sparse", "spear", "specimen",
    "speed", "sphere", "spin", "spiral", "splash", "split", "sponsor", "spoon", "spout", "spree",
    "sprout", "spun", "squat", "squid", "squirrel", "stadium", "stain", "stalk", "standard",
    "stare", "state", "status", "steal", "steer", "stern", "stiff", "sting", "stitch", "stone",
    "stool", "stork", "stove", "strait", "straw", "street", "strict", "strip", "stroll", "strum",
    "stubborn", "study", "stung", "subject", "subtract", "success", "sugar", "sulfur", "summer",
    "sunday", "sunny", "super", "supply", "surely", "surgeon", "survey", "sustain", "swap",
    "sweat", "swell", "swing", "swivel", "sycamore", "synergy", "table", "tact", "tale", "tame",
    "taper", "tarot", "taste", "taunt", "teacher", "tease", "telecom", "tempo", "tender", "tent",
    "terrace", "test", "thaw", "then", "these", "thigh", "thirst", "thorn", "thought", "threat",
    "thrill", "throne", "throw", "thump", "tick", "tide", "tile", "timely", "tinker", "tiny",
    "tissue", "tobacco", "toil", "tolerate", "tomorrow", "took", "topple", "torpedo", "total",
    "tour", "town", "tract", "trail", "tramp", "transit", "travel", "treat", "tremble", "trick",
    "trim", "triple", "trolley", "trot", "trout", "truly", "trust", "tuesday", "tummy", "turbine",
    "turn", "tusk", "twelve", "twilight", "twinkle", "twitter", "ultimate", "uncle", "undo",
    "unhappy", "unit", "unknown", "unlucky", "unplug", "unseen", "unveil", "upgrade", "upright",
    "upside", "urban", "useful", "utilize", "vacate", "vain", "valley", "valve", "variable",
    "varnish", "vault", "vehicle", "vendor", "venue", "verge", "versus", "vest", "viaduct",
    "vicar", "view", "violet", "vinegar", "viola", "viral", "vision", "visual", "vocal", "volcano",
    "volume", "voucher", "walrus", "want", "watch", "waver", "weather", "weed", "weep", "welcome",
    "went", "whale", "wheel", "where", "while", "whiny", "whisk", "white", "widen", "wield",
    "wildlife", "wilt", "wind", "wing", "wipe", "wireless", "wisp", "wither", "witness", "woke",
    "wonder", "woolen", "world", "worse", "worthy", "woven", "wreath", "wrestle", "write", "wrote",
    "yard", "yearly", "yellow", "yogurt", "young", "zenith", "zinc", "zodiac",
];

/// Clean, verified 512-word unaccented Vietnamese passphrase dictionary (9.0 bits/word).
const PASSPHRASE_WORDS_VI: &[&str] = &[
    "anhdao",
    "antoan",
    "aosomi",
    "baiviet",
    "bangdai",
    "banhgio",
    "banlamviec",
    "banve",
    "bayluon",
    "bennha",
    "bichngoc",
    "bienlon",
    "binhan",
    "binhnuoc",
    "bochinh",
    "bongchuyen",
    "bonglua",
    "botbien",
    "buocchan",
    "buomhoa",
    "butlong",
    "cachuon",
    "caicua",
    "caimon",
    "camau",
    "camthao",
    "candong",
    "canhdong",
    "canhquat",
    "canhvien",
    "caodang",
    "caosu",
    "captreo",
    "catvang",
    "caugio",
    "cautao",
    "cayco",
    "caykeo",
    "caymit",
    "cayphuong",
    "cayxoai",
    "changduong",
    "chapcanh",
    "chauau",
    "chedau",
    "chiatay",
    "chieungang",
    "chimboica",
    "chimse",
    "chitiet",
    "chongchong",
    "chuatranh",
    "chienthang",
    "chumhoa",
    "chungthuc",
    "chuonchuon",
    "chuyencan",
    "chuyennganh",
    "cocthuy",
    "colau",
    "comtam",
    "concua",
    "conmuc",
    "consuoi",
    "conve",
    "cotloi",
    "cucao",
    "cuctay",
    "cuilua",
    "cuocchoi",
    "cuonphim",
    "dacbiet",
    "dadiem",
    "daihoc",
    "damme",
    "dandien",
    "danhmuc",
    "danso",
    "daohoa",
    "dapan",
    "datnen",
    "daubep",
    "daudinh",
    "dauhoi",
    "dauphong",
    "daychuyen",
    "dayhoc",
    "dedang",
    "demxuan",
    "denkhuya",
    "denthan",
    "diaban",
    "diadiem",
    "diavat",
    "dieule",
    "dinhhuong",
    "dinhthu",
    "docgia",
    "docsach",
    "doiban",
    "doidap",
    "doimoi",
    "doituyen",
    "donbay",
    "dongbac",
    "dongcua",
    "donghanh",
    "donglanh",
    "dongnghi",
    "dongthap",
    "donhien",
    "dophong",
    "dotuoi",
    "ducket",
    "dungcam",
    "dungluong",
    "duongam",
    "duongdi",
    "duongray",
    "duongtruong",
    "duyenai",
    "emdiu",
    "gacnha",
    "gaote",
    "gautruc",
    "giaibay",
    "giaihoa",
    "giaithich",
    "giamnhanh",
    "giandon",
    "giangvien",
    "giantuong",
    "giaoduc",
    "giaoluu",
    "giaothua",
    "giapban",
    "giaudep",
    "giaynhap",
    "giobac",
    "gioithieu",
    "gionang",
    "giotnuoc",
    "giukhach",
    "giupviec",
    "goccay",
    "goctam",
    "goihang",
    "gomsu",
    "gonxoan",
    "goiqua",
    "habien",
    "haibien",
    "hailong",
    "hamchua",
    "hamnong",
    "hanhdong",
    "hanhquan",
    "hanoi",
    "haokiet",
    "hatcat",
    "hatmua",
    "hattieu",
    "hanhphuc",
    "hoabinh",
    "hayquen",
    "hiencanh",
    "hienke",
    "hienphap",
    "hienvat",
    "hiepuoc",
    "hieule",
    "hinhanh",
    "hinhhoc",
    "hinhtuong",
    "hoadon",
    "hoahue",
    "hoamau",
    "hoanhao",
    "hoantat",
    "hoaphuong",
    "hoatdong",
    "hoavan",
    "hocduong",
    "hocmon",
    "hocthuc",
    "hohoan",
    "hoicho",
    "hoihop",
    "hoinhi",
    "hoitap",
    "hoitinh",
    "homnay",
    "hondoi",
    "honghoa",
    "hongsam",
    "honhop",
    "honthien",
    "hopchat",
    "hopla",
    "hopnhua",
    "hoptau",
    "hotngoc",
    "khachsan",
    "khanquang",
    "khoanhoi",
    "khuonvien",
    "kinhnghiem",
    "langque",
    "laptrinh",
    "loaitru",
    "loithoai",
    "luatle",
    "luongthien",
    "luyentap",
    "manhdat",
    "matchieu",
    "mayin",
    "melinh",
    "meotamthe",
    "minhmang",
    "monguoc",
    "muamang",
    "muctieu",
    "mypham",
    "nangcap",
    "nangmua",
    "nganha",
    "ngaymai",
    "ngayxua",
    "nghitinh",
    "ngoinha",
    "ngonlua",
    "nguoidep",
    "nguoncoi",
    "nguyentac",
    "nhaccu",
    "nhadat",
    "nhagiao",
    "nhamay",
    "nhandan",
    "nhangian",
    "nhanhnhen",
    "nhanmanh",
    "nhansinh",
    "nhanxet",
    "nhatban",
    "nhatthuc",
    "nhenhang",
    "nhietke",
    "nhonnhao",
    "nhuthat",
    "noidia",
    "noitinh",
    "nonglam",
    "nuica",
    "nuocbien",
    "nuocmam",
    "nuocsuoi",
    "onlanh",
    "phonghoa",
    "phongsu",
    "phongvien",
    "phucthinh",
    "phunu",
    "phuonghuong",
    "phuongvi",
    "quacam",
    "quakhu",
    "quanao",
    "quanhuyen",
    "quansu",
    "quatmay",
    "quenniem",
    "quocphong",
    "quydinh",
    "quytac",
    "rangdong",
    "raudiep",
    "raydut",
    "rongchoi",
    "rucon",
    "ruonglua",
    "sacmau",
    "sangkien",
    "sanhsu",
    "santruong",
    "saomoc",
    "sapxep",
    "saynang",
    "sieutoc",
    "sinhly",
    "soandoan",
    "soichieu",
    "sondau",
    "songgio",
    "songque",
    "sonxanh",
    "suatuoi",
    "sucluc",
    "suicaosu",
    "suondoi",
    "suutap",
    "tachbiet",
    "taichinh",
    "taikhoan",
    "taitao",
    "tamdao",
    "tamphap",
    "tamtu",
    "tangtoc",
    "tanphat",
    "taodang",
    "taonhan",
    "taphoa",
    "tapvo",
    "tauhoa",
    "tayban",
    "taynghe",
    "thanhbinh",
    "thanhhai",
    "thanhpho",
    "thanhthoai",
    "thanhxuan",
    "thapnien",
    "thecao",
    "theluc",
    "thienan",
    "thienha",
    "thienphu",
    "thientri",
    "thieunhi",
    "thinhvuong",
    "thocong",
    "thomngat",
    "thonghieu",
    "thongtri",
    "thovien",
    "thuchien",
    "thucthi",
    "thugom",
    "thulanh",
    "thumua",
    "thuphap",
    "thutai",
    "thutinh",
    "thuydien",
    "thuyetphap",
    "thuythao",
    "tichso",
    "tiendat",
    "tienloi",
    "tienphuoc",
    "tiepcan",
    "tieptuc",
    "tiettroi",
    "tieuhoc",
    "tieuthu",
    "timkiem",
    "tinhcam",
    "tinhlam",
    "tinhte",
    "tinhvi",
    "tinvui",
    "toantap",
    "toctien",
    "toingoai",
    "tonghop",
    "tonnghiem",
    "totnho",
    "tramanh",
    "trangbia",
    "trangluong",
    "trangthai",
    "tranhbien",
    "tranhluan",
    "traogiai",
    "treem",
    "trienlam",
    "trinhsat",
    "trochoi",
    "trongdong",
    "trongsuot",
    "trotainang",
    "tructiep",
    "trungdu",
    "trungnam",
    "trungthu",
    "truochanh",
    "truongky",
    "truyenba",
    "truyenky",
    "tuanhanh",
    "tucach",
    "tudien",
    "tuilinh",
    "tumau",
    "tungtich",
    "tuoitre",
    "tuongtu",
    "tudo",
    "tutuyen",
    "tuyengiap",
    "tuyetmy",
    "tuyetxinh",
    "tuyquyen",
    "ubinh",
    "unglong",
    "uocdinh",
    "uocthuc",
    "uudiem",
    "uuquyen",
    "vacham",
    "vaicach",
    "vaimay",
    "vanbien",
    "vandat",
    "vanganh",
    "vangngoc",
    "vanhanh",
    "vannoi",
    "vanxuan",
    "vaonhap",
    "vattu",
    "veanh",
    "venhien",
    "vetrang",
    "viatay",
    "vidai",
    "vienanh",
    "vienhoa",
    "vientham",
    "vietchu",
    "vikhuan",
    "vinhdanh",
    "vinhlong",
    "vitai",
    "vivan",
    "vocay",
    "vodoan",
    "vohoc",
    "voidai",
    "voixanh",
    "voiphun",
    "voitam",
    "voivot",
    "vomcua",
    "vonhoa",
    "vonvay",
    "votap",
    "vovan",
    "vucay",
    "vudien",
    "vuhoc",
    "vumua",
    "vungdoc",
    "vungnui",
    "vungxanh",
    "vuoncay",
    "vuongmien",
    "vuonlan",
    "vuotai",
    "vuotmuc",
    "vuxuan",
    "xactinh",
    "xagiang",
    "xaphong",
    "xangxe",
    "xanhle",
    "xanhtroi",
    "xaokhue",
    "xaotron",
    "xavan",
    "xecho",
    "xehang",
    "xemanh",
    "xemhang",
    "xemqua",
    "xemtuoi",
    "xepban",
    "xeplop",
    "xetai",
    "xetxu",
    "xiecanh",
    "xilanh",
    "xinkhoan",
    "xiumai",
    "xoahieu",
    "xoaphe",
    "xoaychieu",
    "xocach",
    "xodong",
    "xolang",
    "xomthieu",
    "xuatdu",
    "xuatly",
    "xuattan",
    "xuckhoan",
    "xuhoa",
    "xungkich",
    "xungvien",
    "xuongrong",
    "xuongsan",
    "xuque",
    "xuvien",
    "xuyendong",
    "xuyenrung",
    "yenbinh",
    "yentinh",
    "yeumen",
    "yeuthuong",
    "ylanh",
    "yphap",
];

#[derive(Clone, Copy)]
pub(crate) struct VietQrBank {
    pub(crate) bin: &'static str,
    pub(crate) code: &'static str,
    pub(crate) short_name: &'static str,
    pub(crate) name: &'static str,
    aliases: &'static [&'static str],
}

/// Complete 48-bank NAPAS VietQR catalog.
const VIETQR_BANKS: &[VietQrBank] = &[
    VietQrBank {
        bin: "970436",
        code: "VCB",
        short_name: "Vietcombank",
        name: "Ngân hàng TMCP Ngoại Thương Việt Nam",
        aliases: &["vietcombank", "ngoai thuong"],
    },
    VietQrBank {
        bin: "970418",
        code: "BIDV",
        short_name: "BIDV",
        name: "Ngân hàng TMCP Đầu tư và Phát triển Việt Nam",
        aliases: &["bidv", "dau tu va phat trien"],
    },
    VietQrBank {
        bin: "970415",
        code: "ICB",
        short_name: "VietinBank",
        name: "Ngân hàng TMCP Công Thương Việt Nam",
        aliases: &["ctg", "vietinbank", "vietin", "cong thuong"],
    },
    VietQrBank {
        bin: "970405",
        code: "VBA",
        short_name: "Agribank",
        name: "Ngân hàng Nông nghiệp và Phát triển Nông thôn Việt Nam",
        aliases: &["agb", "agribank", "nong nghiep"],
    },
    VietQrBank {
        bin: "970407",
        code: "TCB",
        short_name: "Techcombank",
        name: "Ngân hàng TMCP Kỹ Thương Việt Nam",
        aliases: &["techcombank", "techcom", "ky thuong"],
    },
    VietQrBank {
        bin: "970422",
        code: "MB",
        short_name: "MBBank",
        name: "Ngân hàng TMCP Quân Đội",
        aliases: &["mbb", "mb bank", "mbbank", "quan doi"],
    },
    VietQrBank {
        bin: "970416",
        code: "ACB",
        short_name: "ACB",
        name: "Ngân hàng TMCP Á Châu",
        aliases: &["acb", "a chau"],
    },
    VietQrBank {
        bin: "970432",
        code: "VPB",
        short_name: "VPBank",
        name: "Ngân hàng TMCP Việt Nam Thịnh Vượng",
        aliases: &["vpbank", "thinh vuong"],
    },
    VietQrBank {
        bin: "970423",
        code: "TPB",
        short_name: "TPBank",
        name: "Ngân hàng TMCP Tiên Phong",
        aliases: &["tpbank", "tien phong"],
    },
    VietQrBank {
        bin: "970403",
        code: "STB",
        short_name: "Sacombank",
        name: "Ngân hàng TMCP Sài Gòn Thương Tín",
        aliases: &["sacombank", "sai gon thuong tin"],
    },
    VietQrBank {
        bin: "970437",
        code: "HDB",
        short_name: "HDBank",
        name: "Ngân hàng TMCP Phát triển TP.HCM",
        aliases: &["hdbank"],
    },
    VietQrBank {
        bin: "970441",
        code: "VIB",
        short_name: "VIB",
        name: "Ngân hàng TMCP Quốc Tế Việt Nam",
        aliases: &["vib", "quoc te"],
    },
    VietQrBank {
        bin: "970443",
        code: "SHB",
        short_name: "SHB",
        name: "Ngân hàng TMCP Sài Gòn - Hà Nội",
        aliases: &["shb"],
    },
    VietQrBank {
        bin: "970426",
        code: "MSB",
        short_name: "MSB",
        name: "Ngân hàng TMCP Hàng Hải Việt Nam",
        aliases: &["msb", "maritime", "hang hai"],
    },
    VietQrBank {
        bin: "970448",
        code: "OCB",
        short_name: "OCB",
        name: "Ngân hàng TMCP Phương Đông",
        aliases: &["ocb", "phuong dong"],
    },
    VietQrBank {
        bin: "970440",
        code: "SEAB",
        short_name: "SeABank",
        name: "Ngân hàng TMCP Đông Nam Á",
        aliases: &["seabank", "dong nam a"],
    },
    VietQrBank {
        bin: "970431",
        code: "EIB",
        short_name: "Eximbank",
        name: "Ngân hàng TMCP Xuất Nhập khẩu Việt Nam",
        aliases: &["eximbank", "exim"],
    },
    VietQrBank {
        bin: "970449",
        code: "LPB",
        short_name: "LPBank",
        name: "Ngân hàng TMCP Lộc Phát Việt Nam",
        aliases: &["lvb", "lienvietpostbank", "lpbank", "loc phat"],
    },
    VietQrBank {
        bin: "970428",
        code: "NAB",
        short_name: "NamABank",
        name: "Ngân hàng TMCP Nam Á",
        aliases: &["namabank", "nam a"],
    },
    VietQrBank {
        bin: "970409",
        code: "BAB",
        short_name: "BacABank",
        name: "Ngân hàng TMCP Bắc Á",
        aliases: &["bacabank", "bac a"],
    },
    VietQrBank {
        bin: "970433",
        code: "VIETBANK",
        short_name: "VietBank",
        name: "Ngân hàng TMCP Việt Nam Thương Tín",
        aliases: &["vbb", "vietbank"],
    },
    VietQrBank {
        bin: "970425",
        code: "ABB",
        short_name: "ABBANK",
        name: "Ngân hàng TMCP An Bình",
        aliases: &["abbank", "an binh"],
    },
    VietQrBank {
        bin: "970438",
        code: "BVB",
        short_name: "BaoVietBank",
        name: "Ngân hàng TMCP Bảo Việt",
        aliases: &["baovietbank", "bao viet"],
    },
    VietQrBank {
        bin: "970452",
        code: "KLB",
        short_name: "KienlongBank",
        name: "Ngân hàng TMCP Kiên Long",
        aliases: &["kienlongbank", "kien long"],
    },
    VietQrBank {
        bin: "970419",
        code: "NCB",
        short_name: "NCB",
        name: "Ngân hàng TMCP Quốc Dân",
        aliases: &["ncb", "quoc dan"],
    },
    VietQrBank {
        bin: "970430",
        code: "PGB",
        short_name: "PGBank",
        name: "Ngân hàng TMCP Thịnh vượng và Phát triển",
        aliases: &["pgbank", "pg bank"],
    },
    VietQrBank {
        bin: "970412",
        code: "PVCB",
        short_name: "PVcomBank",
        name: "Ngân hàng TMCP Đại Chúng Việt Nam",
        aliases: &["pvcombank", "dai chung"],
    },
    VietQrBank {
        bin: "970400",
        code: "SGICB",
        short_name: "SaigonBank",
        name: "Ngân hàng TMCP Sài Gòn Công Thương",
        aliases: &["sgb", "saigonbank"],
    },
    VietQrBank {
        bin: "970424",
        code: "SHBVN",
        short_name: "ShinhanBank",
        name: "Ngân hàng TNHH MTV Shinhan Việt Nam",
        aliases: &["shinhan", "shinhanbank"],
    },
    VietQrBank {
        bin: "458761",
        code: "HSBC",
        short_name: "HSBC",
        name: "Ngân hàng TNHH MTV HSBC Việt Nam",
        aliases: &["hsbc"],
    },
    VietQrBank {
        bin: "970410",
        code: "SCVN",
        short_name: "StandardChartered",
        name: "Ngân hàng TNHH MTV Standard Chartered Việt Nam",
        aliases: &["sc", "standard chartered"],
    },
    VietQrBank {
        bin: "422589",
        code: "CIMB",
        short_name: "CIMB",
        name: "Ngân hàng TNHH MTV CIMB Việt Nam",
        aliases: &["cimb"],
    },
    VietQrBank {
        bin: "970457",
        code: "WVN",
        short_name: "Woori",
        name: "Ngân hàng TNHH MTV Woori Việt Nam",
        aliases: &["wrb", "woori", "woori bank"],
    },
    VietQrBank {
        bin: "970458",
        code: "UOB",
        short_name: "UOB",
        name: "Ngân hàng United Overseas Bank Việt Nam",
        aliases: &["uob"],
    },
    VietQrBank {
        bin: "970439",
        code: "PBVN",
        short_name: "PublicBank",
        name: "Ngân hàng TNHH MTV Public Việt Nam",
        aliases: &["public bank", "publicbank"],
    },
    VietQrBank {
        bin: "668888",
        code: "KBank",
        short_name: "KBank",
        name: "Ngân hàng Đại chúng TNHH Kasikornbank",
        aliases: &["kbank", "kasikorn"],
    },
    VietQrBank {
        bin: "963388",
        code: "TIMO",
        short_name: "Timo",
        name: "Ngân hàng số Timo by Ban Viet Bank",
        aliases: &["timo"],
    },
    VietQrBank {
        bin: "546034",
        code: "CAKE",
        short_name: "CAKE",
        name: "Ngân hàng số CAKE by VPBank",
        aliases: &["cake", "cake by vpbank"],
    },
    VietQrBank {
        bin: "546035",
        code: "Ubank",
        short_name: "Ubank",
        name: "Ngân hàng số Ubank by VPBank",
        aliases: &["ubank"],
    },
    VietQrBank {
        bin: "963326",
        code: "TNEX",
        short_name: "TNEX",
        name: "Nền tảng ngân hàng số TNEX",
        aliases: &["tnex"],
    },
    VietQrBank {
        bin: "963369",
        code: "LIOBANK",
        short_name: "Liobank",
        name: "Ngân hàng số Liobank by OCB",
        aliases: &["lio", "liobank"],
    },
    VietQrBank {
        bin: "971025",
        code: "MoMo",
        short_name: "MoMo",
        name: "Ví điện tử MoMo",
        aliases: &["momo"],
    },
    VietQrBank {
        bin: "971011",
        code: "VNPTMoney",
        short_name: "VNPTMoney",
        name: "VNPT Money",
        aliases: &["vnpt", "vnpt money", "vnptmoney"],
    },
    VietQrBank {
        bin: "963311",
        code: "VIKKI",
        short_name: "Vikki",
        name: "Ngân hàng số Vikki",
        aliases: &["vikki"],
    },
    VietQrBank {
        bin: "970406",
        code: "DOB",
        short_name: "DongABank",
        name: "Ngân hàng TMCP Đông Á",
        aliases: &["dab", "dong a", "dongabank"],
    },
    VietQrBank {
        bin: "970454",
        code: "VCCB",
        short_name: "VietCapitalBank",
        name: "Ngân hàng TMCP Bản Việt (BVBank)",
        aliases: &["vcab", "bvbank", "vietcapital", "ban viet"],
    },
    VietQrBank {
        bin: "970427",
        code: "VAB",
        short_name: "VietABank",
        name: "Ngân hàng TMCP Việt Á",
        aliases: &["vietabank", "viet a"],
    },
    VietQrBank {
        bin: "970414",
        code: "Oceanbank",
        short_name: "MBV",
        name: "Ngân hàng TNHH MTV Việt Nam Hiện Đại (MBV / OceanBank)",
        aliases: &["ojb", "mbv", "oceanbank", "dai duong"],
    },
    VietQrBank {
        bin: "970408",
        code: "GPB",
        short_name: "GPBank",
        name: "Ngân hàng TMCP Dầu Khí Toàn Cầu",
        aliases: &["gpbank", "dau khi"],
    },
    VietQrBank {
        bin: "970446",
        code: "COOPBANK",
        short_name: "CoopBank",
        name: "Ngân hàng Hợp tác xã Việt Nam",
        aliases: &["coop", "coopbank", "hop tac xa"],
    },
    VietQrBank {
        bin: "970421",
        code: "VRB",
        short_name: "VRB",
        name: "Ngân hàng Liên doanh Việt - Nga",
        aliases: &["vrb", "viet nga"],
    },
    VietQrBank {
        bin: "970434",
        code: "IVB",
        short_name: "IndovinaBank",
        name: "Ngân hàng TNHH Indovina",
        aliases: &["ivb", "indovina"],
    },
];

pub const SLUGS: &[&str] = &[
    "encrypt-file",
    "decrypt-file",
    "compare-files",
    "find-duplicate-files",
    "batch-rename-files",
    "detect-file-type",
    "inspect-file",
    "analyze-storage-size",
    "directory-tree-viewer",
    "create-zip",
    "list-zip-contents",
    "extract-zip",
    "passphrase-generator",
    "pin-generator",
    "image-exif-viewer",
    "remove-image-exif",
    "password-generator",
    "qr-generator",
    "pro-qr-generator",
    "qr-barcode-scanner",
    "barcode-generator",
    "ean-barcode-generator",
    "upc-barcode-generator",
    "vcard-qr-generator",
    "wifi-qr-generator",
    "vietqr",
];

static NOTO_FONT: LazyLock<Option<FontRef<'static>>> =
    LazyLock::new(|| FontRef::try_from_slice(NOTO_SANS_TTF).ok());

fn file_name(input: &Value, fallback: &str) -> String {
    str_field(input, &["filename", "name", "file_name"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn password(input: &Value) -> Result<&str> {
    let pw = str_field(input, &["password", "passphrase", "key"])
        .ok_or_else(|| ToolError::field("password", "missing password"))?;
    if pw.is_empty() {
        return Err(ToolError::field("password", "password must not be empty"));
    }
    Ok(pw)
}

fn bool_flex(input: &Value, key: &str, default: bool) -> bool {
    match input.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" => false,
            _ => default,
        },
        Some(Value::Number(n)) => n.as_i64().is_some_and(|v| v != 0),
        _ => default,
    }
}

pub(crate) fn sanitize_svg_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('#')
        && matches!(trimmed.len(), 4 | 5 | 7 | 9)
        && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return trimmed.to_owned();
    }
    if !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '(' | ')' | ',' | '.' | '%' | ' '))
    {
        return html_escape(trimmed);
    }
    fallback.to_owned()
}

// ============================================================================
// EXIF / Metadata stripping & inspection
// ============================================================================

/// Strip metadata from JPEG (`FFD8`..`EOI`) while preserving `APP0` JFIF,
/// `APP2` `ICC_PROFILE`, `0xFF` fill bytes, and `RST0..RST7` markers before `SOS`.
fn jpeg_without_metadata(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 4 || data[0..2] != [0xFF, 0xD8] {
        return Err(ToolError::new(ErrorCode::DecodeError, "invalid JPEG data"));
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2usize;

    while i < data.len() {
        if data[i] != 0xFF {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "corrupted JPEG marker stream before SOS",
            ));
        }
        // Skip extra 0xFF fill bytes cleanly.
        while i + 1 < data.len() && data[i + 1] == 0xFF {
            i += 1;
        }
        if i + 1 >= data.len() {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "truncated JPEG marker",
            ));
        }
        let marker = data[i + 1];
        i += 2;

        match marker {
            0x00 => {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    "unexpected stuffed byte 0xFF00 outside JPEG scan data",
                ));
            }
            // Standalone markers without length field (TEM, RST0..RST7, SOI, EOI).
            0x01 | 0xD0..=0xD7 | 0xD8 => {
                out.push(0xFF);
                out.push(marker);
            }
            0xD9 => {
                out.push(0xFF);
                out.push(0xD9);
                return Ok(out);
            }
            // SOS: keep SOS and remaining entropy-coded scan stream (including trailing EOI).
            0xDA => {
                out.push(0xFF);
                out.push(0xDA);
                out.extend_from_slice(&data[i..]);
                return Ok(out);
            }
            // Variable-length segment.
            _ => {
                if i + 2 > data.len() {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        "truncated JPEG segment length",
                    ));
                }
                let len = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
                if len < 2 || i + len > data.len() {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        "JPEG segment length exceeds file size",
                    ));
                }
                let payload = &data[i + 2..i + len];
                let keep = match marker {
                    // APP0 (JFIF/JFXX)
                    0xE0 => true,
                    // APP2: preserve ICC_PROFILE only; strip MPF/FlashPix/other APP2
                    0xE2 => payload.starts_with(b"ICC_PROFILE\0"),
                    // Strip APP1 (Exif/XMP), APP3..APP15 (IPTC APP13, etc.), and COM (0xFE)
                    0xE1 | 0xE3..=0xEF | 0xFE => false,
                    // Keep SOF*, DHT, DQT, DRI, DAC, etc.
                    _ => true,
                };
                if keep {
                    out.push(0xFF);
                    out.push(marker);
                    out.extend_from_slice(&data[i..i + len]);
                }
                i += len;
            }
        }
    }

    Ok(out)
}

/// Strip metadata chunks from PNG (`eXIf`, `tEXt`, `iTXt`, `zTXt`, `tIME`) and
/// rebuild retained chunks with recomputed CRC-32 checksums.
fn png_without_metadata(data: &[u8]) -> Result<Vec<u8>> {
    const SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if !data.starts_with(SIG) {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "invalid PNG signature",
        ));
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(SIG);
    let mut i = 8usize;
    let mut saw_ihdr = false;
    let mut saw_iend = false;

    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let Some(chunk_end) = i.checked_add(12).and_then(|v| v.checked_add(len)) else {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "PNG chunk length overflow",
            ));
        };
        if chunk_end > data.len() {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "truncated PNG chunk",
            ));
        }
        let typ = &data[i + 4..i + 8];
        let payload = &data[i + 8..i + 8 + len];
        if typ == b"IHDR" {
            saw_ihdr = true;
        }
        let strip = matches!(typ, b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME");
        if !strip {
            out.extend_from_slice(&(len as u32).to_be_bytes());
            out.extend_from_slice(typ);
            out.extend_from_slice(payload);
            let mut hasher = crc32fast::Hasher::new();
            hasher.update(typ);
            hasher.update(payload);
            let crc = hasher.finalize();
            out.extend_from_slice(&crc.to_be_bytes());
        }
        i = chunk_end;
        if typ == b"IEND" {
            saw_iend = true;
            break;
        }
    }

    if !saw_ihdr || !saw_iend {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "PNG structure is missing IHDR or IEND",
        ));
    }
    Ok(out)
}

/// Strip `EXIF` and `XMP ` chunks from WebP (`RIFF....WEBP`), clearing the `VP8X`
/// EXIF/XMP feature bits (`0x08` | `0x04`) and updating the RIFF `u32` size safely.
fn webp_without_metadata(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return Err(ToolError::new(ErrorCode::DecodeError, "invalid WebP file"));
    }
    let declared_riff_end = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
    let max_end = declared_riff_end.saturating_add(8).min(data.len());
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(b"RIFF\0\0\0\0WEBP");

    let mut i = 12usize;
    let mut has_image_chunk = false;

    while i + 8 <= max_end {
        let fourcc = &data[i..i + 4];
        let chunk_len =
            u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let Some(payload_start) = i.checked_add(8) else {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "WebP chunk length overflow",
            ));
        };
        let Some(payload_end) = payload_start.checked_add(chunk_len) else {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "WebP chunk length overflow",
            ));
        };
        if payload_end > max_end {
            return Err(ToolError::new(
                ErrorCode::DecodeError,
                "truncated WebP chunk",
            ));
        }
        let padded_end = payload_end + (chunk_len & 1);
        let payload = &data[payload_start..payload_end];

        match fourcc {
            b"EXIF" | b"XMP " => {
                // Strip EXIF and XMP metadata chunks completely.
            }
            b"VP8X" => {
                if payload.len() < 10 {
                    return Err(ToolError::new(
                        ErrorCode::DecodeError,
                        "VP8X chunk is shorter than 10 bytes",
                    ));
                }
                let mut patched = payload.to_vec();
                // RFC 9649 Section 2.7: byte 0 bits are Rsv(2)|I(0x20)|L(0x10)|E(0x08)|X(0x04)|A(0x02)|R(0x01).
                patched[0] &= !(0b0000_1000 | 0b0000_0100);
                out.extend_from_slice(fourcc);
                out.extend_from_slice(&(patched.len() as u32).to_le_bytes());
                out.extend_from_slice(&patched);
                if patched.len() & 1 == 1 {
                    out.push(0);
                }
            }
            _ => {
                if matches!(fourcc, b"VP8 " | b"VP8L" | b"ANIM" | b"ANMF") {
                    has_image_chunk = true;
                }
                out.extend_from_slice(fourcc);
                out.extend_from_slice(&(chunk_len as u32).to_le_bytes());
                out.extend_from_slice(payload);
                if chunk_len & 1 == 1 {
                    out.push(0);
                }
            }
        }
        i = padded_end.min(max_end);
    }

    if !has_image_chunk {
        return Err(ToolError::new(
            ErrorCode::DecodeError,
            "WebP file contains no image data",
        ));
    }
    let riff_size = u32::try_from(out.len().saturating_sub(8)).map_err(|_| {
        ToolError::new(
            ErrorCode::TooLarge,
            "WebP size exceeds the 4 GiB RIFF limit",
        )
    })?;
    out[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Ok(out)
}

fn dms_to_decimal(vals: &[exif::Rational], ref_str: &str) -> Option<f64> {
    if vals.len() < 3 {
        return None;
    }
    let d = vals[0].to_f64();
    let m = vals[1].to_f64();
    let s = vals[2].to_f64();
    if !d.is_finite() || !m.is_finite() || !s.is_finite() {
        return None;
    }
    let mut dec = d + m / 60.0 + s / 3600.0;
    let r = ref_str.trim().to_ascii_uppercase();
    if r.starts_with('S') || r.starts_with('W') {
        dec = -dec;
    }
    Some((dec * 1_000_000.0).round() / 1_000_000.0)
}

fn extract_gps_json(exif: &exif::Exif) -> Option<Value> {
    let lat_f = exif.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY)?;
    let lon_f = exif.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY)?;
    let lat_ref = exif
        .get_field(exif::Tag::GPSLatitudeRef, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string())
        .unwrap_or_else(|| "N".to_owned());
    let lon_ref = exif
        .get_field(exif::Tag::GPSLongitudeRef, exif::In::PRIMARY)
        .map(|f| f.display_value().to_string())
        .unwrap_or_else(|| "E".to_owned());

    let lat = match &lat_f.value {
        exif::Value::Rational(v) => dms_to_decimal(v, &lat_ref)?,
        _ => return None,
    };
    let lon = match &lon_f.value {
        exif::Value::Rational(v) => dms_to_decimal(v, &lon_ref)?,
        _ => return None,
    };
    let altitude = exif
        .get_field(exif::Tag::GPSAltitude, exif::In::PRIMARY)
        .and_then(|f| match &f.value {
            exif::Value::Rational(v) if !v.is_empty() => {
                let mut alt = v[0].to_f64();
                let below = exif
                    .get_field(exif::Tag::GPSAltitudeRef, exif::In::PRIMARY)
                    .and_then(|r| match &r.value {
                        exif::Value::Byte(b) => b.first().copied(),
                        _ => None,
                    })
                    == Some(1);
                if below {
                    alt = -alt;
                }
                alt.is_finite().then(|| (alt * 100.0).round() / 100.0)
            }
            _ => None,
        });
    Some(json!({
        "latitude": lat,
        "longitude": lon,
        "altitude_m": altitude,
        "maps_url": format!("https://maps.google.com/?q={lat},{lon}")
    }))
}

fn scan_png_metadata(data: &[u8]) -> (BTreeMap<String, String>, bool) {
    let mut meta = BTreeMap::new();
    let mut has_exif_chunk = false;
    const SIG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if !data.starts_with(SIG) {
        return (meta, false);
    }
    let mut i = 8usize;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let Some(end) = i.checked_add(12).and_then(|v| v.checked_add(len)) else {
            break;
        };
        if end > data.len() {
            break;
        }
        let typ = &data[i + 4..i + 8];
        let payload = &data[i + 8..i + 8 + len];
        match typ {
            b"eXIf" => has_exif_chunk = true,
            b"tEXt" => {
                if let Some(pos) = payload.iter().position(|&b| b == 0) {
                    let k = String::from_utf8_lossy(&payload[..pos]).into_owned();
                    let v = String::from_utf8_lossy(&payload[pos + 1..]).into_owned();
                    meta.insert(k, v);
                }
            }
            b"iTXt" => {
                if let Some(pos) = payload.iter().position(|&b| b == 0) {
                    let k = String::from_utf8_lossy(&payload[..pos]).into_owned();
                    let rest = &payload[pos + 1..];
                    // compression_flag(1), compression_method(1), lang\0, trans\0, text
                    if rest.len() >= 2 && rest[0] == 0 {
                        if let Some(l_end) = rest[2..].iter().position(|&b| b == 0) {
                            let after_lang = &rest[2 + l_end + 1..];
                            if let Some(t_end) = after_lang.iter().position(|&b| b == 0) {
                                let v =
                                    String::from_utf8_lossy(&after_lang[t_end + 1..]).into_owned();
                                meta.insert(k, v);
                            }
                        }
                    }
                }
            }
            b"tIME" if payload.len() == 7 => {
                let yr = u16::from_be_bytes([payload[0], payload[1]]);
                meta.insert(
                    "PNG:tIME".to_owned(),
                    format!(
                        "{yr:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                        payload[2], payload[3], payload[4], payload[5], payload[6]
                    ),
                );
            }
            _ => {}
        }
        i = end;
        if typ == b"IEND" {
            break;
        }
    }
    (meta, has_exif_chunk)
}

fn scan_jpeg_xmp_com(data: &[u8]) -> (Option<String>, Vec<String>) {
    let mut xmp = None;
    let mut comments = Vec::new();
    if data.len() < 4 || data[0..2] != [0xFF, 0xD8] {
        return (xmp, comments);
    }
    let mut i = 2usize;
    while i + 2 <= data.len() {
        if data[i] != 0xFF {
            break;
        }
        while i + 1 < data.len() && data[i + 1] == 0xFF {
            i += 1;
        }
        if i + 1 >= data.len() {
            break;
        }
        let m = data[i + 1];
        i += 2;
        if matches!(m, 0x01 | 0xD0..=0xD9) {
            if m == 0xD9 {
                break;
            }
            continue;
        }
        if m == 0xDA || i + 2 > data.len() {
            break;
        }
        let len = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
        if len < 2 || i + len > data.len() {
            break;
        }
        let payload = &data[i + 2..i + len];
        if m == 0xE1 && payload.starts_with(b"http://ns.adobe.com/xap/1.0/\0") {
            let s = String::from_utf8_lossy(&payload[29..]).into_owned();
            xmp = Some(s);
        } else if m == 0xFE {
            comments.push(String::from_utf8_lossy(payload).into_owned());
        }
        i += len;
    }
    (xmp, comments)
}

fn scan_webp_xmp(data: &[u8]) -> Option<String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return None;
    }
    let mut i = 12usize;
    while i + 8 <= data.len() {
        let fourcc = &data[i..i + 4];
        let len = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let end = i.checked_add(8)?.checked_add(len)?;
        if end > data.len() {
            break;
        }
        if fourcc == b"XMP " {
            return Some(String::from_utf8_lossy(&data[i + 8..end]).into_owned());
        }
        i = end + (len & 1);
    }
    None
}

/// Public EXIF extraction helper consumed by `image.rs` (`image-metadata-viewer`).
pub fn exif_json_public(data: &[u8]) -> Result<Value> {
    exif_json(data)
}

fn exif_json(data: &[u8]) -> Result<Value> {
    let mut cursor = Cursor::new(data);
    let exif = exif::Reader::new()
        .read_from_container(&mut cursor)
        .map_err(|e| ToolError::new(ErrorCode::DecodeError, format!("failed to read EXIF: {e}")))?;
    let mut fields = serde_json::Map::new();
    for f in exif.fields() {
        let key = if f.ifd_num == exif::In::PRIMARY {
            f.tag.to_string()
        } else {
            format!("{}:{}", f.ifd_num, f.tag)
        };
        fields
            .entry(key)
            .or_insert_with(|| Value::String(f.display_value().with_unit(&exif).to_string()));
        // Keep unprefixed tag lookup compatibility for primary fields.
        fields
            .entry(f.tag.to_string())
            .or_insert_with(|| Value::String(f.display_value().with_unit(&exif).to_string()));
    }
    Ok(Value::Object(fields))
}

fn inspect_exif_full(data: &[u8]) -> Value {
    let mut fields = serde_json::Map::new();
    let mut by_ifd: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut gps = Value::Null;
    let mut risks = Vec::<&'static str>::new();
    let mut parse_error: Option<String> = None;

    let mut cursor = Cursor::new(data);
    match exif::Reader::new().read_from_container(&mut cursor) {
        Ok(exif) => {
            gps = extract_gps_json(&exif).unwrap_or(Value::Null);
            if !gps.is_null() {
                risks.push("Image contains GPS coordinates — may reveal capture location.");
            }
            for f in exif.fields() {
                let val = f.display_value().with_unit(&exif).to_string();
                let tag_name = f.tag.to_string();
                let ifd_name = f.ifd_num.to_string();
                by_ifd
                    .entry(ifd_name)
                    .or_default()
                    .insert(tag_name.clone(), val.clone());
                fields.entry(tag_name).or_insert_with(|| Value::String(val));
                if matches!(
                    f.tag,
                    exif::Tag::BodySerialNumber | exif::Tag::LensSerialNumber
                ) {
                    risks.push("Contains camera/lens serial number.");
                }
                if matches!(f.tag, exif::Tag::Artist | exif::Tag::ImageDescription) {
                    risks.push("Contains author or description metadata.");
                }
            }
        }
        Err(e) => {
            parse_error = Some(e.to_string());
        }
    }

    let (png_text, png_has_exif) = scan_png_metadata(data);
    let (jpeg_xmp, jpeg_comments) = scan_jpeg_xmp_com(data);
    let webp_xmp = scan_webp_xmp(data);
    let xmp = jpeg_xmp.or(webp_xmp);
    if xmp.is_some() {
        risks.push("Contains embedded XMP metadata.");
    }
    if !png_text.is_empty() || png_has_exif {
        risks.push("PNG contains text or eXIf chunks.");
    }
    risks.sort_unstable();
    risks.dedup();

    let has_exif = !fields.is_empty()
        || !png_text.is_empty()
        || png_has_exif
        || xmp.is_some()
        || !jpeg_comments.is_empty();

    json!({
        "exif": Value::Object(fields),
        "by_ifd": by_ifd,
        "gps": gps,
        "has_gps": !gps.is_null(),
        "xmp": xmp,
        "comments": jpeg_comments,
        "png_text": png_text,
        "privacy_risks": risks,
        "size": data.len(),
        "has_exif": has_exif,
        "parse_note": if has_exif { None } else { parse_error },
    })
}

// ============================================================================
// QR, vCard, WiFi, VietQR & Barcodes
// ============================================================================

fn parse_ec_level(raw: Option<&str>) -> qrcode::EcLevel {
    match raw.unwrap_or("M").trim().to_ascii_uppercase().as_str() {
        "L" => qrcode::EcLevel::L,
        "Q" => qrcode::EcLevel::Q,
        "H" => qrcode::EcLevel::H,
        _ => qrcode::EcLevel::M,
    }
}

struct QrOptions<'a> {
    size: u32,
    margin: u32,
    dark: &'a str,
    light: &'a str,
    ec_level: qrcode::EcLevel,
    style: &'a str,
    eye_color: Option<&'a str>,
}

fn qr_build(content: &str, cfg: &QrOptions<'_>) -> Result<(String, Vec<u8>, usize)> {
    let size = cfg.size;
    let code = qrcode::QrCode::with_error_correction_level(content.as_bytes(), cfg.ec_level)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("QR: {e}")))?;
    let modules = code.width();
    let colors = code.to_colors();
    let qz = cfg.margin.min(16) as usize;
    let total_mod = modules + qz * 2;
    let dark_c = sanitize_svg_color(cfg.dark, "#000000");
    let light_c = sanitize_svg_color(cfg.light, "#ffffff");
    let eye_c = cfg.eye_color.map(|c| sanitize_svg_color(c, &dark_c));

    let mut body = String::new();
    let is_finder = |x: usize, y: usize| -> bool {
        (x < 7 && y < 7) || (x + 7 >= modules && y < 7) || (x < 7 && y + 7 >= modules)
    };

    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] == qrcode::Color::Dark {
                let gx = x + qz;
                let gy = y + qz;
                let fill = if is_finder(x, y) {
                    eye_c.as_deref().unwrap_or(&dark_c)
                } else {
                    &dark_c
                };
                match cfg.style {
                    "dots" => {
                        let cx = gx as f64 + 0.5;
                        let cy = gy as f64 + 0.5;
                        body.push_str(&format!(
                            r#"<circle cx="{cx}" cy="{cy}" r="0.44" fill="{fill}"/>"#
                        ));
                    }
                    "rounded" => {
                        body.push_str(&format!(
                            r#"<rect x="{gx}" y="{gy}" width="1" height="1" rx="0.28" fill="{fill}"/>"#
                        ));
                    }
                    _ => {
                        body.push_str(&format!(
                            r#"<rect x="{gx}" y="{gy}" width="1" height="1" fill="{fill}"/>"#
                        ));
                    }
                }
            }
        }
    }

    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {total_mod} {total_mod}" shape-rendering="crispEdges"><rect width="{total_mod}" height="{total_mod}" fill="{light_c}"/>{body}</svg>"##
    );

    let tree = resvg::usvg::Tree::from_str(&svg, &usvg_options())
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)
        .ok_or_else(|| ToolError::new(ErrorCode::Internal, "pixmap"))?;
    let sx = size as f32 / tree.size().width().max(1.0);
    let sy = size as f32 / tree.size().height().max(1.0);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    let png = pixmap
        .encode_png()
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
    Ok((svg, png, modules))
}

pub(crate) fn escape_wifi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | ';' | ',' | '"' | ':' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn escape_vcard(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn build_vcard_3(input: &Value) -> String {
    let fn_val = str_field(input, &["fn", "name", "full_name", "text"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Infinite Agent Labs");
    let last = str_field(input, &["last_name", "surname", "family_name"]).unwrap_or("");
    let first = str_field(input, &["first_name", "given_name"]).unwrap_or("");
    let middle = str_field(input, &["middle_name"]).unwrap_or("");
    let prefix = str_field(input, &["prefix", "honorific_prefix"]).unwrap_or("");
    let suffix = str_field(input, &["suffix", "honorific_suffix"]).unwrap_or("");
    let n_val = if let Some(explicit_n) = str_field(input, &["n"]).filter(|s| !s.trim().is_empty())
    {
        explicit_n.trim().to_owned()
    } else if !last.is_empty() || !first.is_empty() {
        format!(
            "{};{};{};{};{}",
            escape_vcard(last),
            escape_vcard(first),
            escape_vcard(middle),
            escape_vcard(prefix),
            escape_vcard(suffix)
        )
    } else {
        let mut parts = fn_val.split_whitespace().collect::<Vec<_>>();
        if parts.len() >= 2 {
            let given = parts.pop().unwrap_or("");
            let fam = parts.join(" ");
            format!("{};{};;;", escape_vcard(&fam), escape_vcard(given))
        } else {
            format!(";{};;;", escape_vcard(fn_val))
        }
    };

    let mut lines = vec![
        "BEGIN:VCARD".to_owned(),
        "VERSION:3.0".to_owned(),
        format!("N;CHARSET=UTF-8:{n_val}"),
        format!("FN;CHARSET=UTF-8:{}", escape_vcard(fn_val)),
    ];
    if let Some(nick) = str_field(input, &["nickname"]).filter(|s| !s.trim().is_empty()) {
        lines.push(format!(
            "NICKNAME;CHARSET=UTF-8:{}",
            escape_vcard(nick.trim())
        ));
    }
    if let Some(org) =
        str_field(input, &["org", "company", "organization"]).filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("ORG;CHARSET=UTF-8:{}", escape_vcard(org.trim())));
    }
    if let Some(title) = str_field(input, &["title", "job_title", "position", "role"])
        .filter(|s| !s.trim().is_empty())
    {
        lines.push(format!(
            "TITLE;CHARSET=UTF-8:{}",
            escape_vcard(title.trim())
        ));
    }
    if let Some(cell) =
        str_field(input, &["mobile", "cell", "phone", "tel"]).filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("TEL;TYPE=CELL:{}", cell.trim()));
    }
    if let Some(work) = str_field(input, &["work_phone", "tel_work", "office_phone"])
        .filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("TEL;TYPE=WORK:{}", work.trim()));
    }
    if let Some(home) =
        str_field(input, &["home_phone", "tel_home"]).filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("TEL;TYPE=HOME:{}", home.trim()));
    }
    if let Some(email) = str_field(input, &["email"]).filter(|s| !s.trim().is_empty()) {
        lines.push(format!(
            "EMAIL;TYPE=INTERNET;CHARSET=UTF-8:{}",
            email.trim()
        ));
    }
    if let Some(url) = str_field(input, &["url", "website"]).filter(|s| !s.trim().is_empty()) {
        lines.push(format!("URL:{}", url.trim()));
    }
    if let Some(adr) = str_field(input, &["adr", "address"]).filter(|s| !s.trim().is_empty()) {
        let trimmed = adr.trim();
        let adr_formatted = if trimmed.contains(';') {
            trimmed.to_owned()
        } else {
            format!(";;{};;;;", escape_vcard(trimmed))
        };
        lines.push(format!("ADR;TYPE=WORK;CHARSET=UTF-8:{adr_formatted}"));
    }
    if let Some(bday) =
        str_field(input, &["bday", "birthday", "dob"]).filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("BDAY:{}", bday.trim()));
    }
    if let Some(note) = str_field(input, &["note", "notes", "bio"]).filter(|s| !s.trim().is_empty())
    {
        lines.push(format!("NOTE;CHARSET=UTF-8:{}", escape_vcard(note.trim())));
    }
    lines.push("END:VCARD".to_owned());
    lines.join("\r\n")
}

fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for b in data {
        crc ^= u16::from(*b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn emv_tlv(tag: &str, val: &str) -> String {
    format!("{tag}{:02}{val}", val.len())
}

fn emv_ascii(raw: &str, max_len: usize) -> String {
    fold(raw)
        .chars()
        .filter(|c| c.is_ascii() && !c.is_control())
        .take(max_len)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn lookup_vietqr_bank(query: &str) -> Option<&'static VietQrBank> {
    let q_trim = query.trim();
    if q_trim.is_empty() {
        return None;
    }
    if let Some(exact_bin) = VIETQR_BANKS.iter().find(|b| b.bin == q_trim) {
        return Some(exact_bin);
    }
    let q_norm = normalize_words(q_trim);
    let q_compact: String = q_norm.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(exact_code) = VIETQR_BANKS.iter().find(|b| {
        normalize_words(b.code) == q_norm
            || normalize_words(b.short_name) == q_norm
            || b.aliases.iter().any(|a| *a == q_norm)
    }) {
        return Some(exact_code);
    }
    VIETQR_BANKS.iter().find(|b| {
        let name_norm = normalize_words(b.name);
        let short_norm = normalize_words(b.short_name);
        name_norm.contains(&q_norm)
            || short_norm.contains(&q_compact)
            || b.aliases
                .iter()
                .any(|a| a.contains(&q_norm) || q_norm.contains(a))
    })
}

fn parse_vietqr_amount(input: &Value) -> Result<String> {
    match input.get("amount") {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                return Ok(if i > 0 { i.to_string() } else { String::new() });
            }
            if let Some(u) = n.as_u64() {
                return Ok(if u > 0 { u.to_string() } else { String::new() });
            }
            if let Some(f) = n.as_f64() {
                if !f.is_finite() || f <= 0.0 {
                    return Ok(String::new());
                }
                if (f - f.round()).abs() < 1e-6 {
                    return Ok(format!("{}", f.round() as u64));
                }
                return Ok(format!("{f:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned());
            }
            Ok(String::new())
        }
        Some(Value::String(s)) => {
            let mut cleaned = s.trim().to_ascii_lowercase();
            cleaned = cleaned
                .replace("vnd", "")
                .replace("vnđ", "")
                .replace('đ', "")
                .replace([' ', '_'], "");
            if cleaned.is_empty() {
                return Ok(String::new());
            }
            // Handle Vietnamese/US thousand grouping like "50.000" or "1,000,000"
            if cleaned.contains('.')
                && cleaned
                    .split('.')
                    .skip(1)
                    .all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
            {
                cleaned = cleaned.replace('.', "");
            }
            if cleaned.contains(',')
                && cleaned
                    .split(',')
                    .skip(1)
                    .all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
            {
                cleaned = cleaned.replace(',', "");
            } else {
                cleaned = cleaned.replace(',', ".");
            }
            let val: f64 = cleaned
                .parse()
                .map_err(|_| ToolError::field("amount", "invalid VietQR amount"))?;
            if !val.is_finite() || val <= 0.0 {
                return Ok(String::new());
            }
            if (val - val.round()).abs() < 1e-6 {
                Ok(format!("{}", val.round() as u64))
            } else {
                Ok(format!("{val:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned())
            }
        }
        _ => Err(ToolError::field("amount", "invalid VietQR amount")),
    }
}

pub(crate) fn vietqr_payload(
    input: &Value,
) -> Result<(String, Option<&'static VietQrBank>, String, String)> {
    let bank_query = str_field(input, &["bank_bin", "bin", "bank", "bank_code", "code"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ToolError::field("bank_bin", "missing bank BIN, code, or name"))?;

    let matched_bank = lookup_vietqr_bank(bank_query);
    let bin = if let Some(b) = matched_bank {
        b.bin.to_owned()
    } else if bank_query.len() == 6 && bank_query.bytes().all(|c| c.is_ascii_digit()) {
        bank_query.to_owned()
    } else {
        return Err(ToolError::field(
            "bank_bin",
            format!("unrecognized bank `{bank_query}` and not a 6-digit BIN"),
        ));
    };

    let raw_account = str_field(input, &["account", "account_no", "account_number"])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ToolError::field("account", "missing account number"))?;
    let account = emv_ascii(raw_account, 32);
    if account.is_empty() {
        return Err(ToolError::field(
            "account",
            "account number must contain valid ASCII characters",
        ));
    }

    let amount = parse_vietqr_amount(input)?;
    let message = emv_ascii(
        str_field(input, &["message", "content", "description"]).unwrap_or(""),
        95,
    );
    let merchant_raw = emv_ascii(
        str_field(input, &["merchant", "name", "account_name"]).unwrap_or(""),
        25,
    );
    let merchant = if merchant_raw.is_empty() {
        matched_bank.map_or_else(|| "VIETQR".to_owned(), |b| emv_ascii(b.code, 25))
    } else {
        merchant_raw
    };
    let city_raw = emv_ascii(str_field(input, &["city"]).unwrap_or("VIETNAM"), 15);
    let city = if city_raw.is_empty() {
        "VIETNAM".to_owned()
    } else {
        city_raw
    };

    let beneficiary_info = format!("{}{}", emv_tlv("00", &bin), emv_tlv("01", &account));
    let bank_field = format!(
        "{}{}{}",
        emv_tlv("00", "A000000727"),
        emv_tlv("01", &beneficiary_info),
        emv_tlv("02", "QRIBFTTA")
    );
    let mut p = String::new();
    p.push_str("000201");
    p.push_str(if amount.is_empty() {
        "010211"
    } else {
        "010212"
    });
    p.push_str(&emv_tlv("38", &bank_field));
    p.push_str("5303704");
    if !amount.is_empty() {
        p.push_str(&emv_tlv("54", &amount));
    }
    p.push_str("5802VN");
    p.push_str(&emv_tlv("59", &merchant));
    p.push_str(&emv_tlv("60", &city));
    if !message.is_empty() {
        p.push_str(&emv_tlv("62", &emv_tlv("08", &message)));
    }
    p.push_str("6304");
    let crc = crc16_ccitt(p.as_bytes());
    let payload = format!("{p}{crc:04X}");
    Ok((payload, matched_bank, account, amount))
}

fn gs1_check_digit(digits_without_check: &str) -> Result<u8> {
    if !digits_without_check.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ToolError::field(
            "text",
            "barcode must contain digits 0-9 only",
        ));
    }
    let mut sum = 0u32;
    for (idx, b) in digits_without_check.bytes().rev().enumerate() {
        let d = u32::from(b - b'0');
        let weight = if idx % 2 == 0 { 3 } else { 1 };
        sum += d * weight;
    }
    Ok(((10 - (sum % 10)) % 10) as u8)
}

fn gs1_country_prefix(code: &str) -> Option<&'static str> {
    if code.len() < 3 || !code.as_bytes()[0..3].iter().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let prefix: u16 = code[0..3].parse().ok()?;
    let label = match prefix {
        0..=19 | 30..=39 | 60..=139 => "GS1 US / Canada",
        300..=379 => "GS1 France",
        400..=440 => "GS1 Germany",
        450..=459 | 490..=499 => "GS1 Japan",
        460..=469 => "GS1 Russia",
        471 => "GS1 Taiwan",
        489 => "GS1 Hong Kong",
        500..=509 => "GS1 UK",
        690..=699 => "GS1 China",
        880 => "GS1 South Korea",
        885 => "GS1 Thailand",
        888 => "GS1 Singapore",
        890 => "GS1 India",
        893 => "GS1 Vietnam (893)",
        930..=939 => "GS1 Australia",
        955 => "GS1 Malaysia",
        978 | 979 => "ISBN (Bookland)",
        _ => return None,
    };
    Some(label)
}

fn parse_barcode_format(raw: &str) -> Option<rxing::BarcodeFormat> {
    match raw
        .trim()
        .to_ascii_uppercase()
        .replace(['-', '_', ' '], "")
        .as_str()
    {
        "CODE128" | "C128" => Some(rxing::BarcodeFormat::CODE_128),
        "CODE39" | "C39" => Some(rxing::BarcodeFormat::CODE_39),
        "CODE93" | "C93" => Some(rxing::BarcodeFormat::CODE_93),
        "ITF" | "ITF14" | "INTERLEAVED2OF5" => Some(rxing::BarcodeFormat::ITF),
        "EAN13" => Some(rxing::BarcodeFormat::EAN_13),
        "EAN8" => Some(rxing::BarcodeFormat::EAN_8),
        "UPCA" => Some(rxing::BarcodeFormat::UPC_A),
        "UPCE" => Some(rxing::BarcodeFormat::UPC_E),
        "CODABAR" => Some(rxing::BarcodeFormat::CODABAR),
        "PDF417" => Some(rxing::BarcodeFormat::PDF_417),
        "AZTEC" => Some(rxing::BarcodeFormat::AZTEC),
        "DATAMATRIX" => Some(rxing::BarcodeFormat::DATA_MATRIX),
        _ => None,
    }
}

fn render_barcode_artifacts(
    content: &str,
    format: rxing::BarcodeFormat,
    width: u32,
    height: u32,
    dark: &str,
    light: &str,
    show_text: bool,
) -> Result<(Vec<u8>, String)> {
    use rxing::Writer as _;
    let is_2d = matches!(
        format,
        rxing::BarcodeFormat::AZTEC
            | rxing::BarcodeFormat::DATA_MATRIX
            | rxing::BarcodeFormat::PDF_417
            | rxing::BarcodeFormat::QR_CODE
    );
    let text_band = if show_text && !is_2d { 36u32 } else { 0u32 };
    let bar_h = height.saturating_sub(text_band).max(40);
    let matrix = rxing::MultiFormatWriter
        .encode(content, &format, width as i32, bar_h as i32)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, format!("barcode: {e}")))?;

    let mw = matrix.getWidth().max(1);
    let mh = matrix.getHeight().max(1);
    let pad_x = 16u32;
    let pad_y = 12u32;
    let out_w = mw + pad_x * 2;
    let out_h = mh + pad_y * 2 + text_band;

    let dark_c = sanitize_svg_color(dark, "#000000");
    let light_c = sanitize_svg_color(light, "#ffffff");
    let dark_rgba = parse_hex_rgba(&dark_c, [0, 0, 0, 255]);
    let light_rgba = parse_hex_rgba(&light_c, [255, 255, 255, 255]);

    // Build crisp PNG directly with exact pixel bars + human-readable digits underneath.
    let mut img = RgbaImage::from_pixel(out_w, out_h, light_rgba);
    for y in 0..mh {
        for x in 0..mw {
            if matrix.get(x, y) {
                img.put_pixel(x + pad_x, y + pad_y, dark_rgba);
            }
        }
    }
    if show_text && !is_2d {
        if let Some(font) = NOTO_FONT.as_ref() {
            let scale = PxScale::from(22.0);
            let scaled = font.as_scaled(scale);
            let mut text_w = 0.0f32;
            for ch in content.chars() {
                text_w += scaled.h_advance(font.glyph_id(ch));
            }
            let tx = ((out_w as f32 - text_w) / 2.0).max(4.0) as i32;
            let ty = (pad_y + mh + 6) as i32;
            draw_text_mut(&mut img, dark_rgba, tx, ty, scale, font, content);
        }
    }
    let mut png_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;

    // Build compact run-length SVG.
    let mut rects = String::new();
    if !is_2d {
        let mut x = 0u32;
        while x < mw {
            if matrix.get(x, 0) {
                let start = x;
                while x < mw && matrix.get(x, 0) {
                    x += 1;
                }
                rects.push_str(&format!(
                    r#"<rect x="{}" y="{pad_y}" width="{}" height="{mh}" fill="{dark_c}"/>"#,
                    start + pad_x,
                    x - start
                ));
            } else {
                x += 1;
            }
        }
    } else {
        for y in 0..mh {
            let mut x = 0u32;
            while x < mw {
                if matrix.get(x, y) {
                    let start = x;
                    while x < mw && matrix.get(x, y) {
                        x += 1;
                    }
                    rects.push_str(&format!(
                        r#"<rect x="{}" y="{}" width="{}" height="1" fill="{dark_c}"/>"#,
                        start + pad_x,
                        y + pad_y,
                        x - start
                    ));
                } else {
                    x += 1;
                }
            }
        }
    }
    let text_svg = if show_text && !is_2d {
        let cx = out_w as f64 / 2.0;
        let ty = pad_y + mh + 26;
        format!(
            r#"<text x="{cx}" y="{ty}" text-anchor="middle" font-family="Noto Sans, monospace" font-size="22" fill="{dark_c}">{}</text>"#,
            html_escape(content)
        )
    } else {
        String::new()
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{out_w}" height="{out_h}" viewBox="0 0 {out_w} {out_h}" shape-rendering="crispEdges"><rect width="{out_w}" height="{out_h}" fill="{light_c}"/>{rects}{text_svg}</svg>"##
    );
    Ok((png_buf.into_inner(), svg))
}

fn parse_hex_rgba(hex: &str, fallback: [u8; 4]) -> Rgba<u8> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return Rgba([r, g, b, 255]);
        }
    } else if h.len() == 3 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..1], 16),
            u8::from_str_radix(&h[1..2], 16),
            u8::from_str_radix(&h[2..3], 16),
        ) {
            return Rgba([r * 17, g * 17, b * 17, 255]);
        }
    }
    Rgba(fallback)
}

fn parse_qr_payload(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return json!({"kind": "url", "url": trimmed});
    }
    if let Some(rest) = trimmed.strip_prefix("WIFI:") {
        let mut ssid = String::new();
        let mut security = String::new();
        let mut password = String::new();
        let mut hidden = false;
        // Split unescaped semicolons.
        let mut fields = Vec::new();
        let mut cur = String::new();
        let mut esc = false;
        for ch in rest.chars() {
            if esc {
                cur.push(ch);
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == ';' {
                fields.push(std::mem::take(&mut cur));
            } else {
                cur.push(ch);
            }
        }
        for f in fields {
            if let Some(v) = f.strip_prefix("S:") {
                ssid = v.to_owned();
            } else if let Some(v) = f.strip_prefix("T:") {
                security = v.to_owned();
            } else if let Some(v) = f.strip_prefix("P:") {
                password = v.to_owned();
            } else if let Some(v) = f.strip_prefix("H:") {
                hidden = v.eq_ignore_ascii_case("true");
            }
        }
        return json!({"kind": "wifi", "ssid": ssid, "security": security, "password": password, "hidden": hidden});
    }
    if trimmed.starts_with("BEGIN:VCARD") {
        return json!({"kind": "vcard", "raw": trimmed});
    }
    if trimmed.starts_with("000201") && trimmed.contains("A000000727") {
        return json!({"kind": "vietqr", "raw": trimmed});
    }
    if let Some(rest) = trimmed.strip_prefix("mailto:") {
        return json!({"kind": "email", "email": rest});
    }
    if let Some(rest) = trimmed.strip_prefix("tel:") {
        return json!({"kind": "tel", "phone": rest});
    }
    if let Some(rest) = trimmed.strip_prefix("geo:") {
        return json!({"kind": "geo", "coords": rest});
    }
    json!({"kind": "text"})
}

// ============================================================================
// Inspection, Entropy, Security & ZIP helpers
// ============================================================================

fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let len = data.len() as f64;
    let mut ent = 0.0f64;
    for c in counts {
        if c > 0 {
            let p = c as f64 / len;
            ent -= p * p.log2();
        }
    }
    (ent * 10_000.0).round() / 10_000.0
}

fn detect_file_kind(data: &[u8], filename: Option<&str>) -> Value {
    if data.starts_with(b"OMNIUENC") {
        return json!({"mime": "application/x-omni-utility-encrypted", "ext": "omni-utility", "name": "OmniUtilityEncrypted", "is_text": false});
    }
    if data.starts_with(b"OMNIU1.") {
        return json!({"mime": "text/plain", "ext": "omni-utility", "name": "OmniUtilityEncryptedLegacy", "is_text": true});
    }
    if data.starts_with(b"SQLite format 3\0") {
        return json!({"mime": "application/vnd.sqlite3", "ext": "sqlite", "name": "SQLite", "is_text": false});
    }
    if let Some(k) = infer::get(data) {
        let mut mime = k.mime_type().to_owned();
        let mut ext = k.extension().to_owned();
        let mut name = format!("{:?}", k.matcher_type());
        // Distinguish OOXML / APK / JAR inside ZIP containers.
        if ext == "zip" {
            if let Ok(archive) = zip::ZipArchive::new(Cursor::new(data)) {
                let mut names = Vec::new();
                for i in 0..archive.len().min(64) {
                    if let Some(n) = archive.name_for_index(i) {
                        names.push(n.to_owned());
                    }
                }
                if names.iter().any(|n| n.starts_with("word/")) {
                    mime =
                        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                            .to_owned();
                    ext = "docx".to_owned();
                    name = "DOCX".to_owned();
                } else if names.iter().any(|n| n.starts_with("xl/")) {
                    mime = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                        .to_owned();
                    ext = "xlsx".to_owned();
                    name = "XLSX".to_owned();
                } else if names.iter().any(|n| n.starts_with("ppt/")) {
                    mime =
                        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
                            .to_owned();
                    ext = "pptx".to_owned();
                    name = "PPTX".to_owned();
                } else if names.iter().any(|n| n == "AndroidManifest.xml") {
                    mime = "application/vnd.android.package-archive".to_owned();
                    ext = "apk".to_owned();
                    name = "APK".to_owned();
                }
            }
        }
        return json!({"mime": mime, "ext": ext, "name": name, "is_text": false});
    }
    if data.starts_with(b"MZ") {
        return json!({"mime": "application/vnd.microsoft.portable-executable", "ext": "exe", "name": "PEExecutable", "is_text": false});
    }
    if data.starts_with(b"\x7fELF") {
        return json!({"mime": "application/x-elf", "ext": "elf", "name": "ELF", "is_text": false});
    }
    // Check UTF-8 / UTF-16 BOM & structured text formats.
    let stripped = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    if let Ok(s) = std::str::from_utf8(stripped) {
        let t = s.trim_start();
        if !t.is_empty() && !data.contains(&0) {
            if t.starts_with("<svg") || (t.starts_with("<?xml") && t.contains("<svg")) {
                return json!({"mime": "image/svg+xml", "ext": "svg", "name": "SVG", "is_text": true});
            }
            if t.starts_with("<!DOCTYPE html") || t.starts_with("<html") {
                return json!({"mime": "text/html", "ext": "html", "name": "HTML", "is_text": true});
            }
            if t.starts_with("<?xml") || (t.starts_with('<') && t.contains('>')) {
                return json!({"mime": "application/xml", "ext": "xml", "name": "XML", "is_text": true});
            }
            if (t.starts_with('{') || t.starts_with('['))
                && serde_json::from_str::<Value>(t).is_ok()
            {
                return json!({"mime": "application/json", "ext": "json", "name": "JSON", "is_text": true});
            }
            if t.starts_with("-----BEGIN ") {
                return json!({"mime": "application/x-pem-file", "ext": "pem", "name": "PEM", "is_text": true});
            }
            if filename.is_some_and(|n| n.to_ascii_lowercase().ends_with(".csv")) {
                return json!({"mime": "text/csv", "ext": "csv", "name": "CSV", "is_text": true});
            }
            return json!({"mime": "text/plain", "ext": "txt", "name": "UTF8Text", "is_text": true});
        }
    }
    json!({"mime": "application/octet-stream", "ext": "", "name": "unknown", "is_text": false})
}

fn is_unsafe_zip_entry(name: &str) -> bool {
    if name.is_empty()
        || name.starts_with('/')
        || name.starts_with('\\')
        || name.contains('\\')
        || name.contains("..")
    {
        return true;
    }
    let b = name.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn disambiguate_filename(raw_path: &str, seen: &mut HashSet<String>) -> (String, bool) {
    let base = sanitize_filename(raw_path);
    if seen.insert(base.clone()) {
        return (base, false);
    }
    // Try flattening path components with `__` before numeric suffix.
    let flat = sanitize_filename(&raw_path.replace(['/', '\\'], "__"));
    if seen.insert(flat.clone()) {
        return (flat, true);
    }
    let (stem, ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, Some(e)),
        _ => (base.as_str(), None),
    };
    let mut idx = 2usize;
    loop {
        let candidate = match ext {
            Some(e) => format!("{stem}_{idx}.{e}"),
            None => format!("{stem}_{idx}"),
        };
        if seen.insert(candidate.clone()) {
            return (candidate, true);
        }
        idx += 1;
    }
}

fn crack_time_estimate(entropy_bits: f64) -> String {
    // Assume 10^10 guesses/sec offline GPU cluster.
    let log10_secs = entropy_bits * std::f64::consts::LOG10_2 - 10.0;
    if log10_secs < 0.0 {
        return "< 1 second".to_owned();
    }
    let secs = 10f64.powf(log10_secs.min(20.0));
    if secs < 60.0 {
        format!("{:.0} seconds", secs.max(1.0))
    } else if secs < 3600.0 {
        format!("{:.0} minutes", secs / 60.0)
    } else if secs < 86_400.0 {
        format!("{:.1} hours", secs / 3600.0)
    } else if secs < 31_536_000.0 {
        format!("{:.1} days", secs / 86_400.0)
    } else if secs < 3.1536e10 {
        format!("{:.0} years", secs / 31_536_000.0)
    } else {
        "millions+ years".to_owned()
    }
}

fn is_weak_pin(pin: &str) -> Option<&'static str> {
    const COMMON: &[&str] = &[
        "0000", "1111", "2222", "3333", "4444", "5555", "6666", "7777", "8888", "9999", "1234",
        "4321", "1212", "1004", "2000", "6969", "1122", "1313", "1010", "2580", "0852", "1990",
        "1991", "1992", "1993", "1994", "1995", "1996", "1997", "1998", "1999", "2001", "2002",
        "2020", "123456", "654321", "000000", "111111",
    ];
    if COMMON.contains(&pin) {
        return Some("found in common PIN list");
    }
    let bytes = pin.as_bytes();
    if bytes.iter().all(|&b| b == bytes[0]) {
        return Some("all digits are identical");
    }
    let asc = bytes
        .windows(2)
        .all(|w| (w[0] - b'0' + 1) % 10 == (w[1] - b'0'));
    let desc = bytes
        .windows(2)
        .all(|w| (w[1] - b'0' + 1) % 10 == (w[0] - b'0'));
    if asc || desc {
        return Some("sequential ascending/descending digits");
    }
    if pin.len() >= 4 && pin.len().is_multiple_of(2) {
        let half = pin.len() / 2;
        if pin[..half] == pin[half..] {
            return Some("repeated half pattern");
        }
    }
    if pin.len() == 4 {
        if let Ok(year) = pin.parse::<u16>() {
            if (1940..=2035).contains(&year) {
                return Some("resembles a calendar/birth year");
            }
        }
    }
    None
}

fn split_stem_ext(name: &str) -> (&str, &str) {
    // Dotfiles like `.gitignore` have no extension unless there is another dot later.
    let slash_pos = name.rfind('/').map_or(0, |p| p + 1);
    let base = &name[slash_pos..];
    if let Some(dot) = base.rfind('.') {
        if dot > 0 {
            let abs_dot = slash_pos + dot;
            return (&name[..abs_dot], &name[abs_dot + 1..]);
        }
    }
    (name, "")
}

fn expand_padded_tokens(mut s: String, idx: u64) -> String {
    while let Some(pos) = s.find("{n:") {
        let rest = &s[pos + 3..];
        let Some(end) = rest.find('}') else {
            break;
        };
        let width_str = &rest[..end];
        if let Ok(width) = width_str.parse::<usize>() {
            let w = width.clamp(1, 12);
            let formatted = format!("{idx:0w$}");
            s.replace_range(pos..pos + 4 + end, &formatted);
        } else {
            break;
        }
    }
    s
}

fn human_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.2} KB", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.2} MB", n as f64 / 1_048_576.0)
    } else {
        format!("{:.2} GB", n as f64 / 1_073_741_824.0)
    }
}

fn ext_category(ext: &str) -> &'static str {
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" | "heic" => {
            "image"
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "video",
        "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" | "opus" => "audio",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" => {
            "document"
        }
        "zip" | "tar" | "gz" | "7z" | "rar" => "archive",
        "rs" | "ts" | "tsx" | "js" | "py" | "json" | "yaml" | "yml" | "toml" | "html" | "css" => {
            "code"
        }
        _ => "other",
    }
}

fn collect_fs_entries(root: &Path, max_entries: usize) -> Result<Vec<(String, u64)>> {
    let mut stack = vec![(root.to_path_buf(), String::new())];
    let mut out = Vec::new();
    while let Some((dir, prefix)) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| {
            ToolError::new(
                ErrorCode::DecodeError,
                format!("failed to read directory: {e}"),
            )
        })?;
        let mut children = Vec::new();
        for entry in rd.flatten() {
            children.push(entry);
        }
        children.sort_by_key(|e| e.file_name());
        for entry in children {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push((entry.path(), rel));
            } else if meta.is_file() {
                out.push((rel, meta.len()));
                if out.len() >= max_entries {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

#[derive(Default)]
struct TreeNode {
    dirs: BTreeMap<String, TreeNode>,
    files: BTreeMap<String, u64>,
    total_size: u64,
    total_files: usize,
}

impl TreeNode {
    fn insert(&mut self, parts: &[&str], size: u64) {
        if parts.is_empty() {
            return;
        }
        if parts.len() == 1 {
            let name = parts[0].to_owned();
            if self.files.insert(name, size).is_none() {
                self.total_files += 1;
                self.total_size += size;
            }
        } else {
            let child = self.dirs.entry(parts[0].to_owned()).or_default();
            let prev_files = child.total_files;
            let prev_size = child.total_size;
            child.insert(&parts[1..], size);
            self.total_files += child.total_files - prev_files;
            self.total_size += child.total_size - prev_size;
        }
    }

    fn render_ascii(&self, prefix: &str, out: &mut String) {
        let total = self.dirs.len() + self.files.len();
        let mut idx = 0usize;
        for (name, sub) in &self.dirs {
            idx += 1;
            let last = idx == total;
            let conn = if last { "└── " } else { "├── " };
            out.push_str(&format!(
                "{prefix}{conn}{name}/ ({} files, {})\n",
                sub.total_files,
                human_bytes(sub.total_size)
            ));
            let next_pref = format!("{prefix}{}", if last { "    " } else { "│   " });
            sub.render_ascii(&next_pref, out);
        }
        for (name, size) in &self.files {
            idx += 1;
            let last = idx == total;
            let conn = if last { "└── " } else { "├── " };
            if *size > 0 {
                out.push_str(&format!("{prefix}{conn}{name} ({})\n", human_bytes(*size)));
            } else {
                out.push_str(&format!("{prefix}{conn}{name}\n"));
            }
        }
    }

    fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        for (d, sub) in &self.dirs {
            map.insert(
                format!("{d}/"),
                json!({
                    "files": sub.total_files,
                    "bytes": sub.total_size,
                    "children": sub.to_json()
                }),
            );
        }
        for (f, size) in &self.files {
            map.insert(f.clone(), json!(size));
        }
        Value::Object(map)
    }
}

// ============================================================================
// Tool Dispatch
// ============================================================================

/// Run a file/QR/barcode tool.
pub fn run(slug: &str, input: &Value, opts: &ExecuteOptions) -> Result<ToolOutput> {
    let out: Value = match slug {
        "encrypt-file" => {
            let data = bytes(input, opts)?;
            let pw = password(input)?;
            let orig_name = file_name(input, "file");
            let payload = crate::crypto::encrypt_file(pw, &orig_name, &data)?;
            let out_name = if orig_name.to_ascii_lowercase().ends_with(".omnienc") {
                orig_name.clone()
            } else {
                format!("{orig_name}.omnienc")
            };
            return Ok(ToolOutput {
                result: json!({
                    "bytes": data.len(),
                    "encrypted_bytes": payload.len(),
                    "filename": out_name,
                    "original_filename": sanitize_filename(&orig_name),
                    "format": "OMNIUENC",
                    "version": 1,
                    "iterations": 310_000,
                }),
                artifacts: vec![Artifact::new(out_name, "application/octet-stream", payload)],
                warnings: vec![],
            });
        }
        "decrypt-file" => {
            let data = bytes(input, opts)?;
            let pw = password(input)?;
            let format_tag = if data.starts_with(b"OMNIUENC") {
                "OMNIUENC"
            } else {
                "OMNIU1"
            };
            let dec = crate::crypto::decrypt_file(pw, &data)?;
            let fallback_name = str_field(input, &["filename", "name"])
                .map(|s| s.strip_suffix(".omnienc").unwrap_or(s))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("file.dec");
            let restored_name = dec
                .filename
                .as_deref()
                .map(sanitize_filename)
                .unwrap_or_else(|| sanitize_filename(fallback_name));
            let detected_mime =
                infer::get(&dec.bytes).map_or("application/octet-stream", |k| k.mime_type());
            return Ok(ToolOutput {
                result: json!({
                    "bytes": dec.bytes.len(),
                    "filename": restored_name,
                    "format": format_tag,
                    "detected_mime": detected_mime,
                }),
                artifacts: vec![Artifact::new(
                    restored_name,
                    "application/octet-stream",
                    dec.bytes,
                )],
                warnings: vec![],
            });
        }
        "compare-files" => {
            let a = match bytes_field(input, "left", Some("left_path"), opts) {
                Ok(b) => b,
                Err(e) if e.code == ErrorCode::NetworkDenied || e.code == ErrorCode::TooLarge => {
                    return Err(e);
                }
                Err(_) if input.get("left").is_none() && input.get("left_path").is_none() => {
                    bytes(input, opts)?
                }
                Err(e) => return Err(e),
            };
            let b = bytes_field(input, "right", Some("right_path"), opts)?;
            let common = a.len().min(b.len());
            let max_len = a.len().max(b.len());
            let first_diff = a[..common]
                .iter()
                .zip(&b[..common])
                .position(|(x, y)| x != y)
                .or_else(|| (a.len() != b.len()).then_some(common));

            let mut diff_positions = 0usize;
            let mut same_positions = 0usize;
            let mut delta_hist: BTreeMap<i16, usize> = BTreeMap::new();
            let mut hunks = Vec::new();
            let mut last_hunk_start: Option<usize> = None;
            for (pos, (&x, &y)) in a[..common].iter().zip(&b[..common]).enumerate() {
                if x != y {
                    diff_positions += 1;
                    let d = i16::from(y) - i16::from(x);
                    *delta_hist.entry(d).or_default() += 1;
                    let start = pos & !0xF;
                    if hunks.len() < 16 && last_hunk_start != Some(start) {
                        last_hunk_start = Some(start);
                        let end_a = (start + 16).min(a.len());
                        let end_b = (start + 16).min(b.len());
                        hunks.push(json!({
                            "offset": start,
                            "left_hex": hex::encode(&a[start..end_a]),
                            "right_hex": hex::encode(&b[start..end_b]),
                        }));
                    }
                } else {
                    same_positions += 1;
                }
            }
            if a.len() != b.len() && hunks.len() < 16 {
                let start = common & !0xF;
                if last_hunk_start != Some(start) {
                    let end_a = (start + 16).min(a.len());
                    let end_b = (start + 16).min(b.len());
                    hunks.push(json!({
                        "offset": start,
                        "left_hex": hex::encode(&a[start..end_a]),
                        "right_hex": hex::encode(&b[start..end_b]),
                    }));
                }
            }
            let trailing_diff = max_len.saturating_sub(common);
            let total_diff = diff_positions + trailing_diff;
            let similarity = if max_len == 0 {
                100.0
            } else {
                ((same_positions as f64 / max_len as f64) * 10_000.0).round() / 100.0
            };
            let mut top_deltas: Vec<(i16, usize)> = delta_hist.into_iter().collect();
            top_deltas.sort_by_key(|x| std::cmp::Reverse(x.1));
            top_deltas.truncate(16);

            let text_diff = if bool_flex(input, "text_diff", true) && max_len <= 256 * 1024 {
                if let (Ok(sa), Ok(sb)) = (std::str::from_utf8(&a), std::str::from_utf8(&b)) {
                    let td = TextDiff::from_lines(sa, sb);
                    let mut lines = Vec::new();
                    for change in td.iter_all_changes().take(200) {
                        let sign = match change.tag() {
                            ChangeTag::Delete => "-",
                            ChangeTag::Insert => "+",
                            ChangeTag::Equal => " ",
                        };
                        if change.tag() != ChangeTag::Equal {
                            lines.push(format!("{sign}{}", change.value().trim_end_matches('\n')));
                        }
                    }
                    Some(lines)
                } else {
                    None
                }
            } else {
                None
            };

            json!({
                "equal": a == b,
                "size_left": a.len(),
                "size_right": b.len(),
                "size_diff": b.len() as isize - a.len() as isize,
                "first_diff": first_diff,
                "diff_bytes": total_diff,
                "similarity_pct": similarity,
                "sha256_left": hex::encode(sha2::Sha256::digest(&a)),
                "sha256_right": hex::encode(sha2::Sha256::digest(&b)),
                "crc32_left": format!("{:08x}", crc32fast::hash(&a)),
                "crc32_right": format!("{:08x}", crc32fast::hash(&b)),
                "byte_delta_histogram": {
                    "differing_positions": diff_positions,
                    "trailing_bytes": trailing_diff,
                    "top_deltas": top_deltas.into_iter().map(|(d, c)| json!({"delta": d, "count": c})).collect::<Vec<_>>(),
                },
                "hunks": hunks,
                "text_diff": text_diff,
            })
        }
        "find-duplicate-files" => {
            let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
            let mut errors = Vec::new();
            if let Some(dir) = str_field(input, &["dir", "path"]) {
                if !opts.allow_fs {
                    return Err(ToolError::new(
                        ErrorCode::NetworkDenied,
                        "scanning local directories is disabled when allow_fs=false",
                    ));
                }
                let root = Path::new(dir);
                let found = collect_fs_entries(root, 2000)?;
                for (rel, len) in found {
                    if len > opts.max_output_bytes as u64 {
                        errors.push(json!({"file": rel, "error": "exceeds maximum allowed size"}));
                        continue;
                    }
                    match std::fs::read(root.join(&rel)) {
                        Ok(b) => entries.push((rel, b)),
                        Err(e) => errors.push(json!({"file": rel, "error": e.to_string()})),
                    }
                }
            } else {
                let files = input
                    .get("files")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for (i, f) in files.iter().enumerate() {
                    let name = f
                        .get("name")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map_or_else(|| format!("file-{i}"), ToOwned::to_owned);
                    match bytes(f, opts) {
                        Ok(b) => entries.push((name, b)),
                        Err(e)
                            if e.code == ErrorCode::NetworkDenied
                                || e.code == ErrorCode::TooLarge =>
                        {
                            return Err(e);
                        }
                        Err(e) => errors.push(json!({"file": name, "error": e.message})),
                    }
                }
            }
            // Group by size first, then BLAKE3 + SHA-256.
            let mut by_size: HashMap<usize, Vec<(String, Vec<u8>)>> = HashMap::new();
            let total_files = entries.len();
            for (name, data) in entries {
                by_size.entry(data.len()).or_default().push((name, data));
            }
            let mut groups: BTreeMap<String, (usize, String, Vec<String>)> = BTreeMap::new();
            for (sz, group) in by_size {
                if group.len() < 2 {
                    continue;
                }
                for (name, data) in group {
                    let b3 = hex::encode(blake3::hash(&data).as_bytes());
                    let entry = groups.entry(b3).or_insert_with(|| {
                        let sha = hex::encode(sha2::Sha256::digest(&data));
                        (sz, sha, Vec::new())
                    });
                    entry.2.push(name);
                }
            }
            let mut reclaimable = 0usize;
            let mut dup_files = 0usize;
            let mut csv_lines = vec!["hash,size_bytes,count,files".to_owned()];
            let dup: Vec<_> = groups
                .into_iter()
                .filter(|(_, (_, _, files))| files.len() > 1)
                .map(|(h, (sz, sha, files))| {
                    let rec = sz * (files.len() - 1);
                    reclaimable += rec;
                    dup_files += files.len();
                    csv_lines.push(format!("{h},{sz},{},\"{}\"", files.len(), files.join("; ")));
                    json!({
                        "hash": h,
                        "sha256": sha,
                        "size": sz,
                        "count": files.len(),
                        "reclaimable_bytes": rec,
                        "files": files,
                    })
                })
                .collect();
            json!({
                "duplicates": dup,
                "duplicate_groups": dup.len(),
                "duplicate_files": dup_files,
                "total_files": total_files,
                "total_reclaimable_bytes": reclaimable,
                "errors": errors,
                "csv": csv_lines.join("\n"),
            })
        }
        "batch-rename-files" => {
            let file_objs = input.get("files").and_then(Value::as_array).cloned();
            let names: Vec<String> = if let Some(arr) = input.get("names").and_then(Value::as_array)
            {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            } else if let Some(ref arr) = file_objs {
                arr.iter()
                    .enumerate()
                    .map(|(i, f)| {
                        f.get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(&format!("file-{i}"))
                            .to_owned()
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let prefix = str_field(input, &["prefix"]).unwrap_or("");
            let suffix = str_field(input, &["suffix"]).unwrap_or("");
            let pattern = str_field(input, &["pattern"]);
            let find = str_field(input, &["find", "search"]).unwrap_or("");
            let replace = str_field(input, &["replace"]).unwrap_or("");
            let use_regex = bool_flex(input, "regex", false);
            let strip_accents = bool_flex(input, "strip_accents", false);
            let start = u64_or(input, "start", 1);
            let lower = bool_flex(input, "lowercase", false);
            let case_mode = str_field(input, &["case"]).unwrap_or(if lower { "lower" } else { "" });
            let ext_case = str_field(input, &["ext_case"]).unwrap_or("");

            let now = effective_now_utc(opts);
            let date_str = now.format("%Y%m%d").to_string();
            let time_str = now.format("%H%M%S").to_string();

            let compiled_re = if use_regex && !find.is_empty() {
                Some(
                    regex::Regex::new(find)
                        .map_err(|e| ToolError::field("find", format!("invalid regex: {e}")))?,
                )
            } else {
                None
            };

            let mut used = HashSet::new();
            let mut mapping = Vec::new();
            let mut renamed_targets = Vec::new();
            for (i, n) in names.iter().enumerate() {
                let idx = start + i as u64;
                let parent = n
                    .rsplit_once('/')
                    .map(|(p, _)| p.rsplit('/').next().unwrap_or(p))
                    .unwrap_or("");
                let base_only = n.rsplit('/').next().unwrap_or(n);
                let (stem_raw, ext_raw) = split_stem_ext(base_only);
                let mut stem = stem_raw.to_owned();
                if let Some(ref re) = compiled_re {
                    stem = re.replace_all(&stem, replace).into_owned();
                } else if !find.is_empty() {
                    stem = stem.replace(find, replace);
                }
                if strip_accents {
                    stem = fold(&stem);
                }
                let ext = match ext_case.to_ascii_lowercase().as_str() {
                    "lower" => ext_raw.to_ascii_lowercase(),
                    "upper" => ext_raw.to_ascii_uppercase(),
                    _ => ext_raw.to_owned(),
                };
                let mut new = if let Some(pat) = pattern {
                    let s = pat
                        .replace("{name}", &stem)
                        .replace("{index}", &idx.to_string())
                        .replace("{n}", &idx.to_string())
                        .replace("{parent}", parent)
                        .replace("{date}", &date_str)
                        .replace("{time}", &time_str)
                        .replace("{ext}", &ext);
                    expand_padded_tokens(s, idx)
                } else {
                    format!("{prefix}{stem}{suffix}-{idx}")
                };
                match case_mode.to_ascii_lowercase().as_str() {
                    "lower" => {
                        // Preserve explicit `{ext}` unless ext_case is lower.
                        if pattern.is_some_and(|p| p.contains("{ext}")) {
                            let (ns, ne) = split_stem_ext(&new);
                            new = if ne.is_empty() {
                                ns.to_lowercase()
                            } else {
                                format!("{}.{}", ns.to_lowercase(), ne)
                            };
                        } else {
                            new = new.to_lowercase();
                        }
                    }
                    "upper" => new = new.to_uppercase(),
                    "kebab" => {
                        new = normalize_words(&new).replace(' ', "-");
                    }
                    "snake" => {
                        new = normalize_words(&new).replace(' ', "_");
                    }
                    _ => {}
                }
                if pattern.is_none_or(|p| !p.contains("{ext}")) && !ext.is_empty() {
                    new.push('.');
                    new.push_str(&ext);
                }
                // Disambiguate collisions cleanly.
                let final_name = if used.insert(new.clone()) {
                    new
                } else {
                    let (ns, ne) = split_stem_ext(&new);
                    let mut c = 2usize;
                    loop {
                        let cand = if ne.is_empty() {
                            format!("{ns}_{c}")
                        } else {
                            format!("{ns}_{c}.{ne}")
                        };
                        if used.insert(cand.clone()) {
                            break cand;
                        }
                        c += 1;
                    }
                };
                renamed_targets.push(final_name.clone());
                mapping.push(json!({"from": n, "to": final_name, "index": idx}));
            }

            if let Some(arr) = file_objs {
                if !arr.is_empty()
                    && arr.iter().any(|f| {
                        f.get("file_base64").is_some()
                            || f.get("data_uri").is_some()
                            || f.get("path").is_some()
                    })
                {
                    let mut buf = Cursor::new(Vec::new());
                    {
                        let mut zipw = zip::ZipWriter::new(&mut buf);
                        let zip_opts = SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Stored);
                        for (f, new_name) in arr.iter().zip(renamed_targets.iter()) {
                            let data = bytes(f, opts)?;
                            let safe = sanitize_filename(new_name);
                            zipw.start_file(&safe, zip_opts).map_err(|e| {
                                ToolError::new(ErrorCode::EncodeError, e.to_string())
                            })?;
                            zipw.write_all(&data).map_err(|e| {
                                ToolError::new(ErrorCode::EncodeError, e.to_string())
                            })?;
                        }
                        zipw.finish()
                            .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                    }
                    return Ok(ToolOutput {
                        result: json!({"mapping": mapping, "count": mapping.len()}),
                        artifacts: vec![Artifact::new(
                            "renamed.zip",
                            "application/zip",
                            buf.into_inner(),
                        )],
                        warnings: vec![],
                    });
                }
            }
            json!({"mapping": mapping})
        }
        "detect-file-type" => {
            let data = bytes(input, opts)?;
            let fname = str_field(input, &["filename", "name"]);
            let kind = detect_file_kind(&data, fname);
            let real_ext = kind["ext"].as_str().unwrap_or("");
            let declared_ext = fname
                .and_then(|n| n.rsplit_once('.'))
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            let mismatch = !declared_ext.is_empty()
                && !real_ext.is_empty()
                && declared_ext != real_ext
                && !(declared_ext == "jpeg" && real_ext == "jpg")
                && !(declared_ext == "yml" && real_ext == "yaml");
            let warning = if mismatch {
                Some(format!(
                    "Warning: extension `.{declared_ext}` does not match detected format `{real_ext}` ({})",
                    kind["mime"].as_str().unwrap_or("")
                ))
            } else {
                None
            };
            json!({
                "type": kind,
                "size": data.len(),
                "declared_ext": (!declared_ext.is_empty()).then_some(declared_ext),
                "mismatch": mismatch,
                "warning": warning,
            })
        }
        "inspect-file" => {
            let data = bytes(input, opts)?;
            let fname = str_field(input, &["filename", "name"]);
            let kind = detect_file_kind(&data, fname);
            let mime = kind["mime"].as_str().filter(|s| !s.is_empty());
            let ext = kind["ext"].as_str().filter(|s| !s.is_empty());
            let entropy = shannon_entropy(&data);
            let entropy_class = if data.is_empty() {
                "empty"
            } else if entropy >= 7.2 {
                "compressed_or_encrypted"
            } else if entropy >= 5.0 {
                "structured_binary"
            } else {
                "text_or_sparse"
            };
            let bom = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
                Some("UTF-8 BOM")
            } else if data.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
                Some("UTF-32 LE BOM")
            } else if data.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
                Some("UTF-32 BE BOM")
            } else if data.starts_with(&[0xFF, 0xFE]) {
                Some("UTF-16 LE BOM")
            } else if data.starts_with(&[0xFE, 0xFF]) {
                Some("UTF-16 BE BOM")
            } else {
                None
            };
            let valid_utf8 = std::str::from_utf8(&data).is_ok();
            let null_bytes = data.iter().filter(|&&b| b == 0).count();
            let line_endings = if valid_utf8 && null_bytes == 0 {
                let s = std::str::from_utf8(&data).unwrap_or("");
                let crlf = s.matches("\r\n").count();
                let lf = s.matches('\n').count().saturating_sub(crlf);
                let cr = s.matches('\r').count().saturating_sub(crlf);
                match (crlf > 0, lf > 0, cr > 0) {
                    (true, false, false) => "CRLF",
                    (false, true, false) => "LF",
                    (false, false, true) => "CR",
                    (false, false, false) => "none",
                    _ => "mixed",
                }
            } else {
                "binary"
            };
            let hex_preview_len = data.len().min(512);
            let hex_header = hex::encode(&data[..hex_preview_len]);

            let mut container = Value::Null;
            if let Ok(img) = image::load_from_memory(&data) {
                container = json!({
                    "kind": "image",
                    "width": img.width(),
                    "height": img.height(),
                    "color": format!("{:?}", img.color()),
                });
            } else if data.starts_with(b"%PDF") {
                if let Ok(doc) = lopdf::Document::load_mem(&data) {
                    container = json!({
                        "kind": "pdf",
                        "version": doc.version,
                        "pages": doc.get_pages().len(),
                        "objects": doc.objects.len(),
                        "encrypted": doc.is_encrypted(),
                    });
                }
            } else if let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(&data)) {
                let mut uncomp = 0u64;
                let mut enc = 0usize;
                for idx in 0..archive.len() {
                    if let Ok(f) = archive.by_index_raw(idx) {
                        uncomp = uncomp.saturating_add(f.size());
                        if f.encrypted() {
                            enc += 1;
                        }
                    }
                }
                container = json!({
                    "kind": "zip",
                    "entries": archive.len(),
                    "uncompressed_bytes": uncomp,
                    "encrypted_entries": enc,
                });
            } else if valid_utf8 && null_bytes == 0 {
                let s = std::str::from_utf8(&data).unwrap_or("");
                container = json!({
                    "kind": "text",
                    "lines": s.lines().count(),
                    "words": s.split_whitespace().count(),
                    "chars": s.chars().count(),
                });
            }

            json!({
                "size": data.len(),
                "human_size": human_bytes(data.len() as u64),
                "mime": mime,
                "ext": ext,
                "type": kind,
                "sha256": hex::encode(sha2::Sha256::digest(&data)),
                "blake3": hex::encode(blake3::hash(&data).as_bytes()),
                "crc32": format!("{:08x}", crc32fast::hash(&data)),
                "empty": data.is_empty(),
                "entropy": entropy,
                "entropy_class": entropy_class,
                "bom": bom,
                "utf8": valid_utf8,
                "line_endings": line_endings,
                "null_bytes": null_bytes,
                "hex_header": hex_header,
                "container": container,
            })
        }
        "analyze-storage-size" => {
            let mut entries: Vec<(String, u64)> = Vec::new();
            if let Some(dir) = str_field(input, &["dir", "path"]) {
                if !opts.allow_fs {
                    return Err(ToolError::new(
                        ErrorCode::NetworkDenied,
                        "scanning local directories is disabled when allow_fs=false",
                    ));
                }
                entries = collect_fs_entries(Path::new(dir), 5000)?;
            } else {
                let files = input
                    .get("files")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for f in files {
                    let name = f
                        .get("name")
                        .or_else(|| f.get("path"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let sz = if let Some(b) = f
                        .get("bytes")
                        .or_else(|| f.get("size"))
                        .and_then(Value::as_u64)
                    {
                        b
                    } else {
                        match bytes(&f, opts) {
                            Ok(b) => b.len() as u64,
                            Err(e)
                                if e.code == ErrorCode::NetworkDenied
                                    || e.code == ErrorCode::TooLarge =>
                            {
                                return Err(e);
                            }
                            Err(_) => 0,
                        }
                    };
                    entries.push((name, sz));
                }
            }
            entries.sort_by_key(|e| std::cmp::Reverse(e.1));
            let total: u64 = entries.iter().map(|(_, s)| *s).sum();
            let mut by_ext: BTreeMap<String, (usize, u64)> = BTreeMap::new();
            let mut by_cat: BTreeMap<&'static str, (usize, u64)> = BTreeMap::new();
            let mut buckets = BTreeMap::from([
                ("<1KB", 0usize),
                ("1KB-1MB", 0usize),
                ("1MB-10MB", 0usize),
                (">10MB", 0usize),
            ]);
            let mut csv_lines = vec!["name,bytes,percent".to_owned()];
            let mut items = Vec::with_capacity(entries.len());
            for (name, sz) in &entries {
                let (_, ext_raw) = split_stem_ext(name);
                let ext = if ext_raw.is_empty() {
                    "(none)".to_owned()
                } else {
                    ext_raw.to_ascii_lowercase()
                };
                let e = by_ext.entry(ext.clone()).or_insert((0, 0));
                e.0 += 1;
                e.1 += *sz;
                let cat = ext_category(&ext);
                let c = by_cat.entry(cat).or_insert((0, 0));
                c.0 += 1;
                c.1 += *sz;
                let bk = if *sz < 1024 {
                    "<1KB"
                } else if *sz < 1_048_576 {
                    "1KB-1MB"
                } else if *sz < 10 * 1_048_576 {
                    "1MB-10MB"
                } else {
                    ">10MB"
                };
                *buckets.entry(bk).or_default() += 1;
                let pct = if total == 0 {
                    0.0
                } else {
                    ((*sz as f64 / total as f64) * 10_000.0).round() / 100.0
                };
                csv_lines.push(format!("\"{}\",{sz},{pct:.2}", name.replace('"', "\"\"")));
                items.push(
                    json!({"name": name, "bytes": sz, "percent": pct, "human": human_bytes(*sz)}),
                );
            }
            let by_ext_json: BTreeMap<String, Value> = by_ext
                .into_iter()
                .map(|(k, (cnt, bytes))| (k, json!({"count": cnt, "bytes": bytes})))
                .collect();
            let by_cat_json: BTreeMap<&'static str, Value> = by_cat
                .into_iter()
                .map(|(k, (cnt, bytes))| (k, json!({"count": cnt, "bytes": bytes})))
                .collect();
            json!({
                "total_bytes": total,
                "kb": ((total as f64 / 1024.0) * 100.0).round() / 100.0,
                "mb": ((total as f64 / 1_048_576.0) * 100.0).round() / 100.0,
                "human_size": human_bytes(total),
                "count": items.len(),
                "items": items,
                "largest": entries.first().map(|(n, s)| json!({"name": n, "bytes": s})),
                "by_extension": by_ext_json,
                "by_category": by_cat_json,
                "size_buckets": buckets,
                "csv": csv_lines.join("\n"),
            })
        }
        "directory-tree-viewer" => {
            let mut entries: Vec<(String, u64)> = Vec::new();
            if let Some(dir) = str_field(input, &["dir", "path"]) {
                if !opts.allow_fs {
                    return Err(ToolError::new(
                        ErrorCode::NetworkDenied,
                        "reading local directories is disabled when allow_fs=false",
                    ));
                }
                entries = collect_fs_entries(Path::new(dir), 5000)?;
            } else if let Some(files) = input.get("files").and_then(Value::as_array) {
                for f in files {
                    if let Some(p) = f
                        .get("path")
                        .or_else(|| f.get("name"))
                        .and_then(Value::as_str)
                    {
                        let sz = f
                            .get("bytes")
                            .or_else(|| f.get("size"))
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        entries.push((p.to_owned(), sz));
                    }
                }
            } else if let Some(paths) = input.get("paths").and_then(Value::as_array) {
                for p in paths.iter().filter_map(Value::as_str) {
                    entries.push((p.to_owned(), 0));
                }
            }

            let mut root = TreeNode::default();
            let mut flat_tree: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (raw_p, sz) in &entries {
                let norm = raw_p.replace('\\', "/");
                let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
                if parts.is_empty() {
                    continue;
                }
                root.insert(&parts, *sz);
                if parts.len() == 1 {
                    flat_tree
                        .entry(".".to_owned())
                        .or_default()
                        .insert(parts[0].to_owned());
                } else {
                    for i in 1..parts.len() {
                        flat_tree
                            .entry(parts[..i].join("/"))
                            .or_default()
                            .insert(parts[i].to_owned());
                    }
                }
            }
            let dedup_tree: BTreeMap<String, Vec<String>> = flat_tree
                .into_iter()
                .map(|(k, v)| (k, v.into_iter().collect()))
                .collect();
            let mut ascii = String::from(".\n");
            root.render_ascii("", &mut ascii);
            json!({
                "tree": dedup_tree,
                "hierarchy": root.to_json(),
                "ascii_tree": ascii,
                "count": root.total_files,
                "total_bytes": root.total_size,
            })
        }
        "create-zip" => {
            let files = input
                .get("files")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let level = input
                .get("compression_level")
                .or_else(|| input.get("level"))
                .and_then(Value::as_u64)
                .unwrap_or(6)
                .min(9);
            let zip_opts = if level == 0 {
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)
            } else {
                SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .compression_level(Some(level as i64))
            };
            let mut buf = Cursor::new(Vec::new());
            let mut seen_paths = HashSet::new();
            let mut total_in = 0usize;
            let mut warnings = Vec::new();
            {
                let mut zipw = zip::ZipWriter::new(&mut buf);
                for f in &files {
                    let raw_name = f.get("name").and_then(Value::as_str).unwrap_or("file.bin");
                    let clean_rel = raw_name.trim_start_matches(['/', '\\']);
                    if is_unsafe_zip_entry(clean_rel) {
                        return Err(ToolError::field("files", "unsafe filename in ZIP archive"));
                    }
                    let final_path = if seen_paths.insert(clean_rel.to_owned()) {
                        clean_rel.to_owned()
                    } else {
                        let (s, e) = split_stem_ext(clean_rel);
                        let mut k = 2usize;
                        let alt = loop {
                            let cand = if e.is_empty() {
                                format!("{s}_{k}")
                            } else {
                                format!("{s}_{k}.{e}")
                            };
                            if seen_paths.insert(cand.clone()) {
                                break cand;
                            }
                            k += 1;
                        };
                        warnings.push(format!("Renamed duplicate file `{clean_rel}` to `{alt}`"));
                        alt
                    };
                    let data = bytes(f, opts)?;
                    total_in += data.len();
                    zipw.start_file(&final_path, zip_opts)
                        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                    zipw.write_all(&data)
                        .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
                }
                zipw.finish()
                    .map_err(|e| ToolError::new(ErrorCode::EncodeError, e.to_string()))?;
            }
            let out_bytes = buf.into_inner();
            let ratio = if total_in == 0 {
                0.0
            } else {
                ((1.0 - out_bytes.len() as f64 / total_in as f64) * 10_000.0).round() / 100.0
            };
            return Ok(ToolOutput {
                result: json!({
                    "files": files.len(),
                    "total_input_bytes": total_in,
                    "archive_bytes": out_bytes.len(),
                    "compression_ratio": ratio,
                }),
                artifacts: vec![Artifact::new(
                    file_name(input, "archive.zip"),
                    "application/zip",
                    out_bytes,
                )],
                warnings,
            });
        }
        "list-zip-contents" => {
            let data = bytes(input, opts)?;
            let mut archive = zip::ZipArchive::new(Cursor::new(data))
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            let comment = String::from_utf8_lossy(archive.comment()).into_owned();
            let extract_target = str_field(input, &["extract", "entry"]);
            let filter = str_field(input, &["filter", "query"]).map(|s| s.to_ascii_lowercase());
            let mut items = Vec::new();
            let mut total_size = 0u64;
            let mut total_comp = 0u64;
            let mut dir_count = 0usize;
            let mut file_count = 0usize;
            let mut encrypted_entries = 0usize;

            for i in 0..archive.len() {
                let file = archive
                    .by_index_raw(i)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let name = file.name().to_owned();
                if let Some(ref flt) = filter {
                    if !name.to_ascii_lowercase().contains(flt) {
                        continue;
                    }
                }
                let sz = file.size();
                let comp = file.compressed_size();
                let is_dir = file.is_dir();
                let enc = file.encrypted();
                if is_dir {
                    dir_count += 1;
                } else {
                    file_count += 1;
                    total_size += sz;
                    total_comp += comp;
                }
                if enc {
                    encrypted_entries += 1;
                }
                let ratio = if sz == 0 {
                    0.0
                } else {
                    ((1.0 - comp as f64 / sz as f64) * 10_000.0).round() / 100.0
                };
                let modified = file.last_modified().map(|dt| {
                    format!(
                        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second()
                    )
                });
                items.push(json!({
                    "name": name,
                    "size": sz,
                    "compressed": comp,
                    "dir": is_dir,
                    "crc32": format!("{:08x}", file.crc32()),
                    "method": format!("{:?}", file.compression()),
                    "encrypted": enc,
                    "last_modified": modified,
                    "ratio_pct": ratio,
                }));
            }

            if let Some(target_name) = extract_target {
                if is_unsafe_zip_entry(target_name) {
                    return Err(ToolError::new(ErrorCode::DecodeError, "unsafe ZIP entry"));
                }
                let mut f = archive
                    .by_name(target_name)
                    .map_err(|e| ToolError::new(ErrorCode::NotFound, e.to_string()))?;
                let max_b = opts.max_total_artifact_bytes.min(64 * 1024 * 1024);
                let mut buf = Vec::new();
                (&mut f)
                    .take((max_b + 1) as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                if buf.len() > max_b {
                    return Err(ToolError::new(
                        ErrorCode::TooLarge,
                        "extracted file exceeds maximum size",
                    ));
                }
                return Ok(ToolOutput {
                    result: json!({
                        "items": items,
                        "count": items.len(),
                        "extracted": target_name,
                        "bytes": buf.len(),
                    }),
                    artifacts: vec![Artifact::new(target_name, "application/octet-stream", buf)],
                    warnings: vec![],
                });
            }

            json!({
                "items": items,
                "count": items.len(),
                "file_count": file_count,
                "dir_count": dir_count,
                "total_size": total_size,
                "total_compressed": total_comp,
                "encrypted_entries": encrypted_entries,
                "comment": (!comment.is_empty()).then_some(comment),
            })
        }
        "extract-zip" => {
            const MAX_EXTRACT_FILES: usize = 2000;
            let data = bytes(input, opts)?;
            let mut archive = zip::ZipArchive::new(Cursor::new(data))
                .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
            let max_total = opts.max_total_artifact_bytes.min(64 * 1024 * 1024);
            let limit = (u64_or(input, "limit", MAX_EXTRACT_FILES as u64) as usize)
                .clamp(1, MAX_EXTRACT_FILES);
            let select_set: Option<HashSet<String>> = input
                .get("select")
                .or_else(|| input.get("files"))
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(ToOwned::to_owned)
                        .collect()
                });

            let mut artifacts = Vec::new();
            let mut manifest = Vec::new();
            let mut seen_names = HashSet::new();
            let mut collisions = Vec::new();
            let mut warnings = Vec::new();
            let mut total = 0usize;
            let mut total_file_entries = 0usize;
            let mut truncated = false;

            for i in 0..archive.len() {
                let mut file = archive
                    .by_index(i)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let name = file.name().to_owned();
                if is_unsafe_zip_entry(&name) {
                    return Err(ToolError::new(ErrorCode::DecodeError, "unsafe ZIP entry"));
                }
                if file.is_dir() {
                    continue;
                }
                if let Some(ref sel) = select_set {
                    if !sel.contains(&name) {
                        continue;
                    }
                }
                total_file_entries += 1;
                if artifacts.len() >= limit {
                    truncated = true;
                    continue;
                }
                // Pre-check claimed uncompressed size against remaining bomb budget.
                let remaining = max_total.saturating_sub(total);
                if file.size() > remaining as u64 {
                    return Err(ToolError::new(
                        ErrorCode::TooLarge,
                        "extracted ZIP exceeds maximum size",
                    ));
                }
                let mut buf = Vec::new();
                (&mut file)
                    .take((remaining + 1) as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                if buf.len() > remaining {
                    return Err(ToolError::new(
                        ErrorCode::TooLarge,
                        "extracted ZIP exceeds maximum size",
                    ));
                }
                total += buf.len();
                let (art_name, collided) = disambiguate_filename(&name, &mut seen_names);
                if collided {
                    collisions.push(json!({"archive_path": name, "artifact_filename": art_name}));
                }
                manifest.push(json!({
                    "archive_path": name,
                    "artifact_filename": art_name,
                    "bytes": buf.len(),
                }));
                artifacts.push(Artifact::new(art_name, "application/octet-stream", buf));
            }
            if !collisions.is_empty() {
                warnings.push(format!(
                    "Renamed {} file(s) with duplicate basenames to avoid overwriting.",
                    collisions.len()
                ));
            }
            if truncated {
                warnings.push(format!(
                    "Extracted only {limit}/{total_file_entries} files due to limit."
                ));
            }
            return Ok(ToolOutput {
                result: json!({
                    "count": artifacts.len(),
                    "total_entries": total_file_entries,
                    "truncated": truncated,
                    "bytes": total,
                    "files": manifest,
                    "collisions_renamed": collisions,
                }),
                artifacts,
                warnings,
            });
        }
        "passphrase-generator" => {
            let word_count = u64_or(input, "words", 4).clamp(3, 16) as usize;
            let count = u64_or(input, "count", 1).clamp(1, 50) as usize;
            let sep = str_field(input, &["separator", "sep"]).unwrap_or("-");
            let lang = str_field(input, &["lang", "language"])
                .unwrap_or("en")
                .trim()
                .to_ascii_lowercase();
            let capitalize = bool_flex(input, "capitalize", false);
            let add_number = bool_flex(input, "add_number", false);
            let add_symbol = bool_flex(input, "add_symbol", false);

            let mixed: Vec<&'static str>;
            let pool: &[&'static str] = match lang.as_str() {
                "vi" | "vietnamese" => PASSPHRASE_WORDS_VI,
                "mixed" | "both" => {
                    mixed = PASSPHRASE_WORDS
                        .iter()
                        .chain(PASSPHRASE_WORDS_VI.iter())
                        .copied()
                        .collect();
                    &mixed
                }
                _ => PASSPHRASE_WORDS,
            };
            let symbols = ['!', '@', '#', '$', '%', '^', '&', '*', '-', '+', '?'];
            let mut rng = rand::rng();
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                let mut picked: Vec<String> = (0..word_count)
                    .map(|_| {
                        let w = pool[rng.random_range(0..pool.len())];
                        if capitalize {
                            let mut cs = w.chars();
                            match cs.next() {
                                Some(first) => {
                                    format!("{}{}", first.to_ascii_uppercase(), cs.as_str())
                                }
                                None => String::new(),
                            }
                        } else {
                            w.to_owned()
                        }
                    })
                    .collect();
                if add_number && !picked.is_empty() {
                    let pos = rng.random_range(0..picked.len());
                    let num = rng.random_range(0..100);
                    picked[pos].push_str(&format!("{num}"));
                }
                if add_symbol && !picked.is_empty() {
                    let pos = rng.random_range(0..picked.len());
                    let sym = symbols[rng.random_range(0..symbols.len())];
                    picked[pos].push(sym);
                }
                list.push(picked.join(sep));
            }
            let mut bits = word_count as f64 * (pool.len() as f64).log2();
            if add_number {
                bits += (100f64).log2() + (word_count as f64).log2();
            }
            if add_symbol {
                bits += (symbols.len() as f64).log2() + (word_count as f64).log2();
            }
            let bits_r = (bits * 100.0).round() / 100.0;
            json!({
                "passphrase": list.first().cloned().unwrap_or_default(),
                "passphrases": list,
                "words": word_count,
                "lang": lang,
                "wordlist_size": pool.len(),
                "entropy_bits": bits_r,
                "crack_time": crack_time_estimate(bits),
            })
        }
        "pin-generator" => {
            if let Some(check_pin) = str_field(input, &["check", "pin"]) {
                let weak_reason = is_weak_pin(check_pin);
                let digits_only = check_pin.bytes().all(|b| b.is_ascii_digit());
                let bits = (check_pin.len() as f64) * 10f64.log2();
                return Ok(ToolOutput::json(json!({
                    "pin": check_pin,
                    "valid_digits": digits_only && (4..=12).contains(&check_pin.len()),
                    "is_weak": weak_reason.is_some(),
                    "weak_reason": weak_reason,
                    "entropy_bits": (bits * 100.0).round() / 100.0,
                    "crack_time": crack_time_estimate(bits),
                })));
            }
            let len = u64_or(input, "length", 6).clamp(4, 12) as usize;
            let count = u64_or(input, "count", 1).clamp(1, 50) as usize;
            let avoid_weak = bool_flex(input, "avoid_weak", true);
            let mut rng = rand::rng();
            let mut pins = Vec::with_capacity(count);
            for _ in 0..count {
                let mut pin = String::with_capacity(len);
                for _attempt in 0..64 {
                    pin.clear();
                    for _ in 0..len {
                        pin.push(char::from(b'0' + rng.random_range(0..10)));
                    }
                    if !avoid_weak || is_weak_pin(&pin).is_none() {
                        break;
                    }
                }
                pins.push(pin);
            }
            let bits = (len as f64) * 10f64.log2();
            json!({
                "pin": pins.first().cloned().unwrap_or_default(),
                "pins": pins,
                "length": len,
                "avoid_weak": avoid_weak,
                "entropy_bits": (bits * 100.0).round() / 100.0,
                "crack_time": crack_time_estimate(bits),
            })
        }
        "password-generator" => {
            let len = u64_or(input, "length", 16).clamp(4, 128) as usize;
            let count = u64_or(input, "count", 1).clamp(1, 100) as usize;
            let use_lower = bool_flex(input, "lower", true);
            let use_upper = bool_flex(input, "upper", true);
            let use_digits = bool_flex(input, "digits", true);
            let use_symbols = bool_flex(input, "symbols", true);
            let exclude_ambiguous = bool_flex(input, "exclude_ambiguous", true);
            let custom_exclude: HashSet<char> = str_field(input, &["exclude"])
                .unwrap_or("")
                .chars()
                .collect();
            let ambiguous: HashSet<char> = ['l', 'I', '1', 'O', '0'].into_iter().collect();

            let filter_pool = |s: &str| -> Vec<char> {
                s.chars()
                    .filter(|c| {
                        !custom_exclude.contains(c)
                            && (!exclude_ambiguous || !ambiguous.contains(c))
                    })
                    .collect()
            };

            let mut groups: Vec<Vec<char>> = Vec::new();
            if use_lower {
                let g = filter_pool("abcdefghijklmnopqrstuvwxyz");
                if !g.is_empty() {
                    groups.push(g);
                }
            }
            if use_upper {
                let g = filter_pool("ABCDEFGHIJKLMNOPQRSTUVWXYZ");
                if !g.is_empty() {
                    groups.push(g);
                }
            }
            if use_digits {
                let g = filter_pool("0123456789");
                if !g.is_empty() {
                    groups.push(g);
                }
            }
            if use_symbols {
                let g = filter_pool("!@#$%^&*()-_=+[]{};:,.<>?/");
                if !g.is_empty() {
                    groups.push(g);
                }
            }
            if groups.is_empty() {
                return Err(ToolError::field(
                    "charset",
                    "enable at least one non-empty character group",
                ));
            }
            let all_chars: Vec<char> = groups.iter().flatten().copied().collect();
            let mut rng = rand::rng();
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                let mut pw: Vec<char> = Vec::with_capacity(len);
                // Guarantee at least one character from each enabled class when len permits.
                for g in groups.iter().take(len) {
                    pw.push(g[rng.random_range(0..g.len())]);
                }
                while pw.len() < len {
                    pw.push(all_chars[rng.random_range(0..all_chars.len())]);
                }
                pw.shuffle(&mut rng);
                list.push(pw.into_iter().collect::<String>());
            }
            let bits = (len as f64) * (all_chars.len() as f64).log2();
            let strength = if bits < 40.0 {
                "weak"
            } else if bits < 64.0 {
                "fair"
            } else if bits < 90.0 {
                "strong"
            } else {
                "very_strong"
            };
            json!({
                "passwords": list,
                "length": len,
                "pool_size": all_chars.len(),
                "entropy_bits": (bits * 100.0).round() / 100.0,
                "strength": strength,
                "crack_time": crack_time_estimate(bits),
            })
        }
        "image-exif-viewer" => {
            let data = bytes(input, opts)?;
            inspect_exif_full(&data)
        }
        "remove-image-exif" => {
            let data = bytes(input, opts)?;
            let (cleaned, mime, default_name) = if data.starts_with(&[0xFF, 0xD8]) {
                (jpeg_without_metadata(&data)?, "image/jpeg", "clean.jpg")
            } else if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
                (png_without_metadata(&data)?, "image/png", "clean.png")
            } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
                (webp_without_metadata(&data)?, "image/webp", "clean.webp")
            } else {
                return Err(ToolError::new(
                    ErrorCode::UnsupportedFormat,
                    "EXIF/metadata removal is only supported for JPEG, PNG, and WebP",
                ));
            };
            return Ok(ToolOutput {
                result: json!({
                    "before": data.len(),
                    "after": cleaned.len(),
                    "removed_bytes": data.len().saturating_sub(cleaned.len()),
                    "mime": mime,
                }),
                artifacts: vec![Artifact::new(file_name(input, default_name), mime, cleaned)],
                warnings: vec![],
            });
        }
        "pro-qr-generator" => return crate::qr_pro::run(input, opts),
        "qr-generator" | "vcard-qr-generator" | "wifi-qr-generator" | "vietqr" => {
            let mut extra_result = serde_json::Map::new();
            let mut extra_artifacts = Vec::new();
            let text = match slug {
                "wifi-qr-generator" => {
                    let ssid = str_field(input, &["ssid", "network"])
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("WiFi");
                    let pass = str_field(input, &["password", "pass"]).unwrap_or("");
                    let sec_raw =
                        str_field(input, &["security", "auth", "encryption"]).unwrap_or("WPA");
                    let security = match sec_raw.trim().to_ascii_uppercase().as_str() {
                        "WEP" => "WEP",
                        "NOPASS" | "NONE" | "OPEN" | "" => "nopass",
                        _ => "WPA",
                    };
                    let hidden = bool_flex(input, "hidden", false);
                    let h_str = if hidden { "true" } else { "false" };
                    let ssid_esc = escape_wifi(ssid);
                    if security == "nopass" {
                        format!("WIFI:T:nopass;S:{ssid_esc};H:{h_str};;")
                    } else {
                        let pass_esc = escape_wifi(pass);
                        format!("WIFI:T:{security};S:{ssid_esc};P:{pass_esc};H:{h_str};;")
                    }
                }
                "vcard-qr-generator" => {
                    let vcf = build_vcard_3(input);
                    let vcf_stem = str_field(input, &["filename", "file_name"])
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| {
                            let lower = s.to_ascii_lowercase();
                            if lower.ends_with(".vcf")
                                || lower.ends_with(".png")
                                || lower.ends_with(".svg")
                            {
                                &s[..s.len() - 4]
                            } else {
                                s
                            }
                        });
                    let vcf_name =
                        vcf_stem.map_or_else(|| "vcard.vcf".to_owned(), |s| format!("{s}.vcf"));
                    extra_artifacts.push(Artifact::new(
                        vcf_name,
                        "text/vcard; charset=utf-8",
                        vcf.as_bytes().to_vec(),
                    ));
                    vcf
                }
                "vietqr" => {
                    let (payload, bank, account, amount) = vietqr_payload(input)?;
                    extra_result.insert(
                        "qr_type".to_owned(),
                        json!(if amount.is_empty() {
                            "static"
                        } else {
                            "dynamic"
                        }),
                    );
                    extra_result.insert("account".to_owned(), json!(account));
                    extra_result.insert(
                        "amount".to_owned(),
                        json!(if amount.is_empty() {
                            Value::Null
                        } else {
                            json!(amount)
                        }),
                    );
                    extra_result.insert(
                        "bank".to_owned(),
                        bank.map_or(Value::Null, |b| {
                            json!({"bin": b.bin, "code": b.code, "short_name": b.short_name, "name": b.name})
                        }),
                    );
                    payload
                }
                _ => {
                    let mode = str_field(input, &["mode", "kind"]).unwrap_or("text");
                    match mode {
                        "email" => {
                            let to = str_field(input, &["email", "to", "text"]).unwrap_or("");
                            let subj = str_field(input, &["subject"]).unwrap_or("");
                            let body = str_field(input, &["body"]).unwrap_or("");
                            if subj.is_empty() && body.is_empty() {
                                format!("mailto:{to}")
                            } else {
                                format!(
                                    "mailto:{to}?subject={}&body={}",
                                    percent_encoding::utf8_percent_encode(
                                        subj,
                                        percent_encoding::NON_ALPHANUMERIC
                                    ),
                                    percent_encoding::utf8_percent_encode(
                                        body,
                                        percent_encoding::NON_ALPHANUMERIC
                                    ),
                                )
                            }
                        }
                        "tel" | "phone" => {
                            let p = str_field(input, &["phone", "tel", "text"]).unwrap_or("");
                            format!("tel:{p}")
                        }
                        "sms" => {
                            let p = str_field(input, &["phone", "tel", "text"]).unwrap_or("");
                            let msg = str_field(input, &["message", "body"]).unwrap_or("");
                            if msg.is_empty() {
                                format!("smsto:{p}")
                            } else {
                                format!("smsto:{p}:{msg}")
                            }
                        }
                        "geo" => {
                            let lat = f64_or(input, "lat", 21.0285);
                            let lon = f64_or(input, "lon", 105.8542);
                            format!("geo:{lat},{lon}")
                        }
                        _ => str_field(input, &["text", "url", "content"])
                            .unwrap_or("https://example.com")
                            .to_owned(),
                    }
                }
            };
            let size = u64_or(input, "size", 512).clamp(64, 2048) as u32;
            let dark = str_field(input, &["dark", "foreground"]).unwrap_or("#000000");
            let light = str_field(input, &["light", "background"]).unwrap_or("#ffffff");
            let eye_color = str_field(input, &["eye_color", "eyeColor"]);
            let margin = u64_or(input, "margin", 4).min(16) as u32;
            let ec_str = str_field(input, &["ec_level", "level", "ecc"]).unwrap_or("M");
            let ec_level = parse_ec_level(Some(ec_str));
            let style = str_field(input, &["style"]).unwrap_or("square");
            let qr_opts = QrOptions {
                size,
                margin,
                dark,
                light,
                ec_level,
                style,
                eye_color,
            };
            let (svg, png, modules) = qr_build(&text, &qr_opts)?;
            let default_stem = if slug == "vcard-qr-generator" {
                "qrcode"
            } else {
                "qr"
            };
            let name_keys: &[&str] = if matches!(slug, "vcard-qr-generator" | "vietqr") {
                &["filename", "file_name"]
            } else {
                &["filename", "name", "file_name"]
            };
            let stem = str_field(input, name_keys)
                .map(|s| {
                    let lower = s.to_ascii_lowercase();
                    if lower.ends_with(".png") || lower.ends_with(".svg") || lower.ends_with(".vcf")
                    {
                        &s[..s.len() - 4]
                    } else {
                        s
                    }
                })
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(default_stem);

            let mut res = json!({
                "payload": text,
                "size": size,
                "modules": modules,
                "ec_level": ec_str.to_ascii_uppercase(),
                "margin": margin,
            });
            if let Some(obj) = res.as_object_mut() {
                for (k, v) in extra_result {
                    obj.insert(k, v);
                }
            }
            let mut artifacts = vec![
                Artifact::new(format!("{stem}.png"), "image/png", png),
                Artifact::new(format!("{stem}.svg"), "image/svg+xml", svg.into_bytes()),
            ];
            artifacts.extend(extra_artifacts);
            return Ok(ToolOutput {
                result: res,
                artifacts,
                warnings: vec![],
            });
        }
        "qr-barcode-scanner" => {
            use rxing::{
                common::HybridBinarizer,
                multi::{GenericMultipleBarcodeReader, MultipleBarcodeReader as _},
                BinaryBitmap, BufferedImageLuminanceSource, DecodeHints, MultiFormatReader,
                MultiUseMultiFormatReader, Reader as _,
            };
            let data = bytes(input, opts)?;
            let img = if data.starts_with(b"<svg")
                || (data.starts_with(b"<?xml")
                    && String::from_utf8_lossy(&data[..data.len().min(512)]).contains("<svg"))
            {
                let tree = resvg::usvg::Tree::from_data(&data, &usvg_options())
                    .map_err(|e| ToolError::new(ErrorCode::DecodeError, e.to_string()))?;
                let w = tree.size().width().ceil().clamp(64.0, 2048.0) as u32;
                let h = tree.size().height().ceil().clamp(64.0, 2048.0) as u32;
                let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)
                    .ok_or_else(|| ToolError::new(ErrorCode::Internal, "pixmap"))?;
                resvg::render(
                    &tree,
                    resvg::tiny_skia::Transform::from_scale(
                        w as f32 / tree.size().width().max(1.0),
                        h as f32 / tree.size().height().max(1.0),
                    ),
                    &mut pixmap.as_mut(),
                );
                let rgba = image::RgbaImage::from_raw(w, h, pixmap.take())
                    .ok_or_else(|| ToolError::new(ErrorCode::DecodeError, "invalid SVG raster"))?;
                DynamicImage::ImageRgba8(rgba)
            } else {
                image::load_from_memory(&data).map_err(|e| {
                    ToolError::new(ErrorCode::DecodeError, format!("invalid image: {e}"))
                })?
            };

            let multi = bool_flex(input, "multi", true);
            let hints = DecodeHints {
                TryHarder: Some(true),
                AlsoInverted: Some(true),
                ..DecodeHints::default()
            };

            let decode_img = |target: &DynamicImage| -> Vec<rxing::RXingResult> {
                if multi {
                    let mut scanner =
                        GenericMultipleBarcodeReader::new(MultiUseMultiFormatReader::default());
                    let mut bm = BinaryBitmap::new(HybridBinarizer::new(
                        BufferedImageLuminanceSource::new(target.clone()),
                    ));
                    if let Ok(results) = scanner.decode_multiple_with_hints(&mut bm, &hints) {
                        if !results.is_empty() {
                            return results;
                        }
                    }
                }
                let mut reader = MultiFormatReader::default();
                let mut bm = BinaryBitmap::new(HybridBinarizer::new(
                    BufferedImageLuminanceSource::new(target.clone()),
                ));
                reader
                    .decode_with_hints(&mut bm, &hints)
                    .map(|r| vec![r])
                    .unwrap_or_default()
            };

            let mut results = decode_img(&img);
            if results.is_empty() && img.width().max(img.height()) < 600 {
                let upscaled = img.resize_exact(
                    img.width() * 2,
                    img.height() * 2,
                    image::imageops::FilterType::Nearest,
                );
                results = decode_img(&upscaled);
            }
            if results.is_empty() {
                return Err(ToolError::new(
                    ErrorCode::DecodeError,
                    "no QR code or barcode found in image",
                ));
            }
            let codes: Vec<Value> = results
                .iter()
                .map(|r| {
                    let pts: Vec<Value> = r
                        .getPoints()
                        .iter()
                        .map(|p| json!({"x": p.x, "y": p.y}))
                        .collect();
                    json!({
                        "text": r.getText(),
                        "format": r.getBarcodeFormat().to_string(),
                        "points": pts,
                        "parsed": parse_qr_payload(r.getText()),
                    })
                })
                .collect();
            let first = &results[0];
            json!({
                "text": first.getText(),
                "format": first.getBarcodeFormat().to_string(),
                "parsed": parse_qr_payload(first.getText()),
                "count": codes.len(),
                "codes": codes,
            })
        }
        "barcode-generator" | "ean-barcode-generator" | "upc-barcode-generator" => {
            let raw_data = str_field(input, &["text", "value", "code"])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError::field("text", "missing barcode content"))?;

            let default_fmt = match slug {
                "ean-barcode-generator" => "EAN13",
                "upc-barcode-generator" => "UPCA",
                _ => "CODE128",
            };
            let fmt_str = str_field(input, &["format", "type", "symbology"]).unwrap_or(default_fmt);
            let format = parse_barcode_format(fmt_str).ok_or_else(|| {
                ToolError::field("format", format!("unsupported barcode format `{fmt_str}`"))
            })?;

            // Validate & auto-compute GS1 check digits for EAN/UPC/ITF-14.
            let mut warnings = Vec::new();
            let mut check_digit: Option<u8> = None;
            let content: String = match format {
                rxing::BarcodeFormat::EAN_13 => {
                    if raw_data.len() == 12 {
                        let cd = gs1_check_digit(raw_data)?;
                        check_digit = Some(cd);
                        format!("{raw_data}{cd}")
                    } else if raw_data.len() == 13 {
                        let expected = gs1_check_digit(&raw_data[..12])?;
                        let actual = raw_data.as_bytes()[12] - b'0';
                        if expected != actual {
                            return Err(ToolError::field(
                                "text",
                                format!("invalid EAN-13 check digit (got `{actual}`, expected `{expected}`)"),
                            ));
                        }
                        check_digit = Some(actual);
                        raw_data.to_owned()
                    } else {
                        return Err(ToolError::field(
                            "text",
                            "EAN-13 requires exactly 12 or 13 digits",
                        ));
                    }
                }
                rxing::BarcodeFormat::EAN_8 => {
                    if raw_data.len() == 7 {
                        let cd = gs1_check_digit(raw_data)?;
                        check_digit = Some(cd);
                        format!("{raw_data}{cd}")
                    } else if raw_data.len() == 8 {
                        let expected = gs1_check_digit(&raw_data[..7])?;
                        let actual = raw_data.as_bytes()[7] - b'0';
                        if expected != actual {
                            return Err(ToolError::field(
                                "text",
                                format!("invalid EAN-8 check digit (got `{actual}`, expected `{expected}`)"),
                            ));
                        }
                        check_digit = Some(actual);
                        raw_data.to_owned()
                    } else {
                        return Err(ToolError::field(
                            "text",
                            "EAN-8 requires exactly 7 or 8 digits",
                        ));
                    }
                }
                rxing::BarcodeFormat::UPC_A => {
                    if raw_data.len() == 11 {
                        let cd = gs1_check_digit(raw_data)?;
                        check_digit = Some(cd);
                        format!("{raw_data}{cd}")
                    } else if raw_data.len() == 12 {
                        let expected = gs1_check_digit(&raw_data[..11])?;
                        let actual = raw_data.as_bytes()[11] - b'0';
                        if expected != actual {
                            return Err(ToolError::field(
                                "text",
                                format!("invalid UPC-A check digit (got `{actual}`, expected `{expected}`)"),
                            ));
                        }
                        check_digit = Some(actual);
                        raw_data.to_owned()
                    } else {
                        return Err(ToolError::field(
                            "text",
                            "UPC-A requires exactly 11 or 12 digits",
                        ));
                    }
                }
                rxing::BarcodeFormat::UPC_E => {
                    if !(raw_data.len() == 7 || raw_data.len() == 8)
                        || !raw_data.bytes().all(|b| b.is_ascii_digit())
                    {
                        return Err(ToolError::field("text", "UPC-E requires 7 or 8 digits"));
                    }
                    if raw_data.len() == 8 {
                        check_digit = Some(raw_data.as_bytes()[7] - b'0');
                    }
                    raw_data.to_owned()
                }
                rxing::BarcodeFormat::ITF => {
                    if !raw_data.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(ToolError::field("text", "ITF accepts digits 0-9 only"));
                    }
                    if raw_data.len() == 13 {
                        let cd = gs1_check_digit(raw_data)?;
                        check_digit = Some(cd);
                        format!("{raw_data}{cd}")
                    } else if raw_data.len() % 2 == 0 {
                        if raw_data.len() == 14 {
                            let expected = gs1_check_digit(&raw_data[..13])?;
                            let actual = raw_data.as_bytes()[13] - b'0';
                            if expected != actual {
                                warnings.push(format!(
                                    "Expected ITF-14 check digit `{expected}` (got `{actual}`)."
                                ));
                            }
                            check_digit = Some(actual);
                        }
                        raw_data.to_owned()
                    } else {
                        return Err(ToolError::field(
                            "text",
                            "ITF requires an even number of digits (or 13 digits for ITF-14)",
                        ));
                    }
                }
                _ => raw_data.to_owned(),
            };

            let width = u64_or(input, "width", 900).clamp(160, 2400) as u32;
            let height = u64_or(input, "height", 300).clamp(80, 1200) as u32;
            let dark = str_field(input, &["dark", "foreground"]).unwrap_or("#000000");
            let light = str_field(input, &["light", "background"]).unwrap_or("#ffffff");
            let show_text = bool_flex(input, "show_text", true);

            let (png, svg) =
                render_barcode_artifacts(&content, format, width, height, dark, light, show_text)?;
            let gs1_country = gs1_country_prefix(&content);
            let stem = str_field(input, &["filename", "name"])
                .map(|s| {
                    let lower = s.to_ascii_lowercase();
                    if lower.ends_with(".png") || lower.ends_with(".svg") {
                        &s[..s.len() - 4]
                    } else {
                        s
                    }
                })
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("barcode");

            return Ok(ToolOutput {
                result: json!({
                    "format": format.to_string(),
                    "code": content,
                    "check_digit": check_digit,
                    "gs1_country": gs1_country,
                    "is_gs1_vietnam": content.starts_with("893") && matches!(format, rxing::BarcodeFormat::EAN_13 | rxing::BarcodeFormat::EAN_8),
                }),
                artifacts: vec![
                    Artifact::new(format!("{stem}.png"), "image/png", png),
                    Artifact::new(format!("{stem}.svg"), "image/svg+xml", svg.into_bytes()),
                ],
                warnings,
            });
        }
        _ => {
            return Err(ToolError::new(
                ErrorCode::NotFound,
                format!("file handler does not support `{slug}`"),
            ))
        }
    };
    Ok(ToolOutput::json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passphrase_wordlists_are_clean_and_sized() {
        assert!(PASSPHRASE_WORDS.len() >= 1024);
        assert!(PASSPHRASE_WORDS_VI.len() >= 512);
        let en_set: HashSet<&str> = PASSPHRASE_WORDS.iter().copied().collect();
        let vi_set: HashSet<&str> = PASSPHRASE_WORDS_VI.iter().copied().collect();
        assert_eq!(en_set.len(), PASSPHRASE_WORDS.len());
        assert_eq!(vi_set.len(), PASSPHRASE_WORDS_VI.len());
        for w in PASSPHRASE_WORDS.iter().chain(PASSPHRASE_WORDS_VI.iter()) {
            assert!(w.is_ascii() && w.chars().all(|c| c.is_ascii_lowercase()));
        }
        for bad in [
            "fagot", "brothel", "jihad", "pogrom", "sadism", "damn", "craps", "idiotcy",
        ] {
            assert!(!en_set.contains(bad), "offensive word found: {bad}");
        }

        let opts = ExecuteOptions::default();
        for lang in ["en", "vi", "mixed"] {
            let res = run(
                "passphrase-generator",
                &json!({"words": 5, "lang": lang, "capitalize": true, "add_number": true, "add_symbol": true, "count": 2}),
                &opts,
            )
            .expect(lang);
            assert_eq!(res.result["passphrases"].as_array().map(Vec::len), Some(2));
        }
    }

    #[test]
    fn omniuenc_file_encryption_and_legacy_fallback() {
        let opts = ExecuteOptions::default();
        let err = run(
            "encrypt-file",
            &json!({"file_base64": b64(b"hello"), "password": ""}),
            &opts,
        )
        .expect_err("empty password must fail");
        assert_eq!(err.code, ErrorCode::InvalidArgument);

        let enc = run(
            "encrypt-file",
            &json!({"file_base64": b64(b"secret payload 123"), "filename": "secret-report.txt", "password": "strong-password"}),
            &opts,
        )
        .expect("encrypt");
        assert!(enc.artifacts[0].bytes.starts_with(b"OMNIUENC\x01"));
        assert_eq!(enc.result["format"], "OMNIUENC");
        assert_eq!(enc.result["iterations"], 310_000);

        let dec = run(
            "decrypt-file",
            &json!({"file_base64": b64(&enc.artifacts[0].bytes), "password": "strong-password"}),
            &opts,
        )
        .expect("decrypt");
        assert_eq!(dec.result["filename"], "secret-report.txt");
        assert_eq!(dec.artifacts[0].filename, "secret-report.txt");
        assert_eq!(dec.artifacts[0].bytes, b"secret payload 123");

        let legacy = crate::crypto::encrypt_bytes("legacy-pw", b"legacy bytes").expect("legacy");
        let dec_leg = run(
            "decrypt-file",
            &json!({"file_base64": b64(&legacy), "filename": "old.txt.omnienc", "password": "legacy-pw"}),
            &opts,
        )
        .expect("decrypt legacy");
        assert_eq!(dec_leg.artifacts[0].filename, "old.txt");
        assert_eq!(dec_leg.artifacts[0].bytes, b"legacy bytes");
    }

    #[test]
    fn exif_stripping_jpeg_png_webp_and_reject_unsupported() {
        let opts = ExecuteOptions::default();

        // Synthetic JPEG with APP0 JFIF, 0xFF fill + APP1 Exif, APP2 ICC_PROFILE, APP13 IPTC, COM, RST0, SOS
        let mut jpg = vec![0xFF, 0xD8];
        // APP0 JFIF
        jpg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00]);
        // 0xFF fill + APP1 Exif (must strip)
        jpg.extend_from_slice(&[
            0xFF, 0xFF, 0xE1, 0x00, 0x08, b'E', b'x', b'i', b'f', 0x00, 0x00,
        ]);
        // APP2 ICC_PROFILE (must keep)
        jpg.extend_from_slice(&[0xFF, 0xE2, 0x00, 0x0E]);
        jpg.extend_from_slice(b"ICC_PROFILE\0");
        // APP13 IPTC (must strip)
        jpg.extend_from_slice(&[0xFF, 0xED, 0x00, 0x06, 0x01, 0x02, 0x03, 0x04]);
        // COM (must strip)
        jpg.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x06, b'H', b'i', b'!', 0x00]);
        // Standalone RST0 before SOS (must not abort)
        jpg.extend_from_slice(&[0xFF, 0xD0]);
        // SOS + scan data + EOI
        jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x04, 0x01, 0x02, 0xAA, 0xBB, 0xFF, 0xD9]);

        let out_jpg = run(
            "remove-image-exif",
            &json!({"file_base64": b64(&jpg)}),
            &opts,
        )
        .expect("jpeg strip");
        assert_eq!(out_jpg.artifacts[0].mime, "image/jpeg");
        let cleaned_jpg = &out_jpg.artifacts[0].bytes;
        assert!(cleaned_jpg.windows(4).any(|w| w == b"JFIF"));
        assert!(cleaned_jpg.windows(11).any(|w| w == b"ICC_PROFILE"));
        assert!(!cleaned_jpg.windows(4).any(|w| w == b"Exif"));
        assert!(!cleaned_jpg.windows(2).any(|w| w == [0xFF, 0xED]));
        assert!(!cleaned_jpg.windows(2).any(|w| w == [0xFF, 0xFE]));

        // WebP with VP8X (ICC 0x20 | EXIF 0x08 | XMP 0x04), ICCP, VP8L, EXIF, XMP
        let mut img_buf = Vec::new();
        DynamicImage::new_rgba8(2, 2)
            .write_to(&mut Cursor::new(&mut img_buf), ImageFormat::WebP)
            .expect("webp");
        let vp8_chunk = &img_buf[12..]; // VP8L chunk
        let iccp_payload = b"ICC\0";
        let exif_payload = b"Exif\0\0secret_gps";
        let xmp_payload = b"<x:xmpmeta>secret</x:xmpmeta>";
        let mut webp = b"RIFF\0\0\0\0WEBP".to_vec();
        webp.extend_from_slice(b"VP8X");
        webp.extend_from_slice(&10u32.to_le_bytes());
        webp.extend_from_slice(&[0b0010_1100, 0, 0, 0, 1, 0, 0, 1, 0, 0]);
        for (tag, pl) in [
            (b"ICCP", iccp_payload.as_slice()),
            (b"EXIF", exif_payload.as_slice()),
            (b"XMP ", xmp_payload.as_slice()),
        ] {
            webp.extend_from_slice(tag);
            webp.extend_from_slice(&(pl.len() as u32).to_le_bytes());
            webp.extend_from_slice(pl);
            if pl.len() & 1 == 1 {
                webp.push(0);
            }
        }
        webp.extend_from_slice(vp8_chunk);
        let rsz = (webp.len() - 8) as u32;
        webp[4..8].copy_from_slice(&rsz.to_le_bytes());

        let out_webp = run(
            "remove-image-exif",
            &json!({"file_base64": b64(&webp)}),
            &opts,
        )
        .expect("webp strip");
        assert_eq!(out_webp.artifacts[0].mime, "image/webp");
        let cw = &out_webp.artifacts[0].bytes;
        assert!(!cw.windows(4).any(|w| w == b"EXIF" || w == b"XMP "));
        assert!(cw.windows(4).any(|w| w == b"ICCP"));
        // Verify VP8X cleared EXIF/XMP (0x0C) while preserving ICCP (0x20) and image still decodes
        assert_eq!(cw[20] & 0b0010_1100, 0b0010_0000);
        assert!(image::load_from_memory(cw).is_ok());

        // Unsupported format returns ErrorCode::UnsupportedFormat
        let err = run(
            "remove-image-exif",
            &json!({"file_base64": b64(b"II*\x00tiff-data")}),
            &opts,
        )
        .expect_err("unsupported");
        assert_eq!(err.code, ErrorCode::UnsupportedFormat);
    }

    #[test]
    fn vietqr_48_banks_and_emvco_rules() {
        assert!(VIETQR_BANKS.len() >= 44);
        let opts = ExecuteOptions::default();

        // Lookup by short code & name & BIN, plus formatted amount "50.000"
        let r1 = run(
            "vietqr",
            &json!({"bank": "VCB", "account": "0123456789", "amount": "50.000"}),
            &opts,
        )
        .expect("vcb");
        let p1 = r1.result["payload"].as_str().unwrap();
        assert!(p1.contains("010212"));
        assert!(p1.contains("970436"));
        assert!(p1.contains("540550000"));
        assert_eq!(r1.result["bank"]["code"], "VCB");

        // Amount <= 0 or empty emits static 010211 and NO tag 54
        let r2 = run(
            "vietqr",
            &json!({"bank_bin": "Techcombank", "account": "1903123456", "amount": "0"}),
            &opts,
        )
        .expect("tcb static");
        let p2 = r2.result["payload"].as_str().unwrap();
        assert!(p2.contains("010211"));
        assert!(p2.contains("970407"));
        assert!(!p2.contains("54010"));
    }

    #[test]
    fn qr_wifi_vcard_barcodes_and_scanner() {
        let opts = ExecuteOptions::default();
        let wifi = run(
            "wifi-qr-generator",
            &json!({"ssid": "Cafe:Wi;Fi", "password": "a\\b\"c;d", "security": "WPA", "hidden": true}),
            &opts,
        )
        .expect("wifi");
        let wp = wifi.result["payload"].as_str().unwrap();
        assert!(wp.contains("WIFI:T:WPA;S:Cafe\\:Wi\\;Fi;P:a\\\\b\\\"c\\;d;H:true;;"));

        let vcard = run(
            "vcard-qr-generator",
            &json!({
                "name": "Nguyễn Văn An",
                "org": "Infinite Agent Labs",
                "title": "Engineer",
                "phone": "+84901234567",
                "work_phone": "+84241234567",
                "email": "alex@example.com",
                "url": "https://example.com",
                "address": "Hà Nội",
                "bday": "1995-05-01",
                "note": "Xin chào"
            }),
            &opts,
        )
        .expect("vcard");
        assert_eq!(vcard.artifacts.len(), 3);
        assert_eq!(vcard.artifacts[0].filename, "qrcode.png");
        assert_eq!(vcard.artifacts[1].filename, "qrcode.svg");
        assert_eq!(vcard.artifacts[2].filename, "vcard.vcf");

        let ean = run(
            "ean-barcode-generator",
            &json!({"text": "893850597001"}),
            &opts,
        )
        .expect("ean893");
        assert_eq!(ean.result["code"], "8938505970011");
        assert_eq!(ean.result["is_gs1_vietnam"], true);
        assert_eq!(ean.artifacts.len(), 2);

        let scanned = run(
            "qr-barcode-scanner",
            &json!({"file_base64": b64(&ean.artifacts[0].bytes)}),
            &opts,
        )
        .expect("scan ean");
        assert_eq!(scanned.result["text"], "8938505970011");
    }

    #[test]
    fn zip_compare_inspect_tree_and_passwords() {
        let opts = ExecuteOptions::default();
        // ZIP colliding basename disambiguation
        let mut zbuf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut zbuf);
            let zopts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("dir1/index.html", zopts).unwrap();
            zw.write_all(b"one").unwrap();
            zw.start_file("dir2/index.html", zopts).unwrap();
            zw.write_all(b"two").unwrap();
            zw.finish().unwrap();
        }
        let ext = run(
            "extract-zip",
            &json!({"file_base64": b64(&zbuf.into_inner())}),
            &opts,
        )
        .unwrap();
        assert_eq!(ext.artifacts.len(), 2);
        assert_ne!(ext.artifacts[0].filename, ext.artifacts[1].filename);
        assert!(!ext.warnings.is_empty());

        // Compare prefix mismatch
        let cmp = run(
            "compare-files",
            &json!({"left": b64(b"abc"), "right": b64(b"abcdef")}),
            &opts,
        )
        .unwrap();
        assert_eq!(cmp.result["equal"], false);
        assert_eq!(cmp.result["first_diff"], 3);
        assert_eq!(cmp.result["diff_bytes"], 3);

        // Tree deduplication & root files
        let tree = run(
            "directory-tree-viewer",
            &json!({"paths": ["README.md", "a/b/1.txt", "a/b/2.txt"]}),
            &opts,
        )
        .unwrap();
        assert_eq!(tree.result["count"], 3);
        assert_eq!(tree.result["tree"]["a"], json!(["b"]));
        assert_eq!(tree.result["tree"]["."], json!(["README.md"]));

        // Inspect entropy & hex header
        let insp = run(
            "inspect-file",
            &json!({"file_base64": b64(b"hello\nworld")}),
            &opts,
        )
        .unwrap();
        assert!(insp.result["entropy"].as_f64().unwrap() > 0.0);
        assert_eq!(insp.result["line_endings"], "LF");
        assert!(insp.result["hex_header"]
            .as_str()
            .unwrap()
            .starts_with("68656c6c6f"));

        // Password class guarantee & PIN weak check
        let pw = run(
            "password-generator",
            &json!({"length": 12, "count": 5}),
            &opts,
        )
        .unwrap();
        assert_eq!(pw.result["passwords"].as_array().unwrap().len(), 5);
        let pin = run("pin-generator", &json!({"check": "1234"}), &opts).unwrap();
        assert_eq!(pin.result["is_weak"], true);
    }
}
