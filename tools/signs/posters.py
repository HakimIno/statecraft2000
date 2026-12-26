"""Paint the posters of the four countries, one sheet for each.

    python tools/signs/posters.py STILLS   write assets/runtime/signs/*_posters.png

`STILLS` is the folder that `still.py` has filled. A sheet is 2048 by 1024 pixels:

    y    0  8 upright posters of 256 x 384
    y  384  4 wide ones of 512 x 288
    y  672  32 marks of brands of 128 x 128, in two rows
    y  928  a line of words of 2048 x 96 that goes on where it ends

`Piece` in `buildings/mason.rs` and `piece_at` in `boxes.wgsl` read them by the same
numbers. No brand here is a real one: the words say what is sold.
Letters as in `build.py`. Needs Pillow.
"""
import colorsys
import math
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build import OUT, centred, fitted, font  # noqa: E402

# Drawn larger and made smaller, so that edges are smooth.
FINE = 3
POSTER, WIDE, MARK, RIBBON = (256, 384), (512, 288), (128, 128), (2048, 96)

RED, WINE, ROSE, BLUSH, ORANGE, SAND = "#c8231c", "#4d0d17", "#e0567e", "#f7d3d6", "#ee7a22", "#efe2cc"
GOLD, YELLOW, CREAM, WHITE, SILVER = "#e2b04a", "#f8cf26", "#f8f1e4", "#ffffff", "#dfe4ea"
BLACK, INK, NAVY, BLUE, SKY, ICE = "#0d0d10", "#1d1f24", "#101f45", "#1c50b8", "#4fa6e0", "#d8ecf8"
GREEN, PINE, LEAF, TEAL, MINT, PLUM, LILAC = "#138a4c", "#0d3b2b", "#7fae3c", "#0e7d83", "#cfe9dc", "#3b1a55", "#cdb9ee"

# Upright: the thing, how it is laid out, two tones of the ground, the letters, then the
# words: large, small and at the foot. Wide ones have no layout.
POSTERS = {
    "japan": (
        "jp",
        [
            ("phone", "above", NAVY, "#5a2f8f", WHITE, "新登場", "この秋、いちばん美しい。", "スマートフォン"),
            ("ramen", "upright", "#2a0f0b", "#8f1d12", YELLOW, "濃厚味噌", "期間限定", "らーめん"),
            ("perfume", "thin", SAND, "#f9f3e7", "#4a3420", "香り、はじまる。", "EAU DE FLEUR", "香水"),
            ("can_red", "bleed", "#f4f8fb", "#a9d3ee", RED, "キンと冷えてる", "強炭酸", "炭酸飲料"),
            ("camera", "above", "#e9ebee", "#aeb6bf", INK, "一瞬を、永遠に。", "あたらしい眼。", "デジタルカメラ"),
            ("cat", "sale", RED, "#e6483a", YELLOW, "大感謝祭", "最大50%OFF", "全館"),
            ("watch", "thin", "#0f1828", "#31486b", SILVER, "時を、纏う。", "CHRONOMETER", "腕時計"),
            ("lipstick", "upright", "#f8d9dc", "#ee9fb0", "#8d1029", "恋する赤", "新色", "口紅"),
        ],
        [
            ("laptop", "#0c1230", "#3e3aa0", WHITE, "仕事も、遊びも。", "薄く、軽く、速く。", "ノートパソコン"),
            ("burger", "#ffd23a", "#f39a1d", "#5a1a0c", "がぶっと、いこう。", "てりやきバーガー", "本日発売"),
            ("sofa", "#f4ece0", "#d9c7ae", "#4a3626", "くつろぎの週末へ。", "家具・インテリア", "7F"),
            ("headphones", "#16514f", "#0b2b33", "#f2eadb", "音に、包まれる。", "ワイヤレスヘッドホン", "新発売"),
        ],
        "カメラ 時計 家電 おもちゃ ゲーム 化粧品 お酒 スポーツ 本 眼鏡",
    ),
    "china": (
        "sc",
        [
            ("phone_gold", "above", "#1a0a10", "#7d1c1e", "#f6d9a0", "焕新上市", "拍出每一刻精彩", "智能手机"),
            ("boba", "bleed", "#fff3df", "#f3c98c", "#7a3a17", "一口清甜", "现做现卖", "珍珠奶茶"),
            ("perfume_rose", "thin", "#fbe9ec", "#f1c3cd", "#7c2741", "花漾时光", "FLORAL", "香水"),
            ("can_green", "above", "#e8f6e4", "#8fd1a0", PINE, "冰爽一夏", "0糖0脂", "气泡饮料"),
            ("watch_gold", "thin", "#0e1a15", "#2d4a3b", "#edcf8f", "时光如金", "AUTOMATIC", "腕表"),
            ("gift", "sale", "#c5161d", "#e8412c", "#ffe08a", "年中大促", "全场5折起", "全馆"),
            ("bag", "upright", "#f3e6d6", "#d9b48f", "#6d2418", "优雅随行", "新品", "真皮手袋"),
            ("lipstick", "bleed", "#2a0710", "#a3142f", "#ffd9c9", "绽放红颜", "丝绒质感", "唇膏"),
        ],
        [
            ("laptop", "#e9eef5", "#a8bddb", NAVY, "轻薄 随心", "全天续航", "笔记本电脑"),
            ("ramen", "#7a150f", "#c8331d", "#ffe3a1", "一碗好面", "手工现拉", "牛肉拉面"),
            ("headphones_red", "#14141a", "#3c3f4c", WHITE, "听见世界", "主动降噪", "无线耳机"),
            ("sofa_green", "#f4f0e4", "#cddcc9", PINE, "舒适的家", "秋季上新", "家居生活"),
        ],
        "手机 数码 家电 服饰 美妆 珠宝 餐饮 影院 超市 玩具",
    ),
    "korea": (
        "kr",
        [
            ("phone", "above", "#d9e6ff", "#8fb0f2", NAVY, "새로운 시작", "빛나는 순간을 담다", "스마트폰"),
            ("burger", "bleed", "#ffe36b", "#f7b21f", "#7c1d0d", "한입 가득", "신메뉴", "수제버거"),
            ("perfume", "thin", "#f6efe6", "#e2cfb8", "#54402b", "향기로운 하루", "PARFUM", "향수"),
            ("can_blue", "above", "#e2f3ff", "#7dc3f0", "#0f3f8f", "톡 쏘는 시원함", "제로 슈거", "탄산음료"),
            ("headphones", "thin", "#22262e", "#59626f", "#f1ede4", "음악에 빠지다", "WIRELESS", "헤드폰"),
            ("gift", "sale", "#e6315a", "#f7668a", WHITE, "봄맞이 세일", "최대 70%", "전 층"),
            ("bag_black", "thin", "#ece8e1", "#c9c2b6", INK, "일상의 품격", "LEATHER", "가죽 가방"),
            ("lipstick", "above", "#ffd7dd", "#f28fa5", "#8a0f2d", "오늘의 레드", "촉촉한 발색", "립스틱"),
        ],
        [
            ("laptop", "#101522", "#2b4a78", WHITE, "가볍게, 강하게", "하루 종일 배터리", "노트북"),
            ("boba", "#fbe7cf", "#e9b57f", "#5f2c12", "달콤한 휴식", "흑당 버블티", "버블티"),
            ("pad", "#5b2bd6", "#ef4fa0", WHITE, "게임을 시작하자", "이번 주말", "게임 축제"),
            ("sofa", "#eaf0ee", "#b9cfc9", "#26423d", "편안한 우리 집", "가구 특별전", "리빙관"),
        ],
        "패션 뷰티 가전 식품 영화관 서점 문구 스포츠 키즈 리빙",
    ),
    "singapore": (
        "sc",
        [
            ("phone", "above", "#1b0f3a", "#d13f7c", WHITE, "BRIGHTER", "than ever before", "SMARTPHONES"),
            ("cone", "bleed", "#c9f0ea", "#7fd3c9", "#0b5a57", "COOL DOWN", "12 flavours", "GELATO"),
            ("watch", "thin", "#f0f2f5", "#c3cbd6", NAVY, "MAKE TIME", "since the first hour", "FINE WATCHES"),
            ("can_red", "above", "#ffeceb", "#f5a59c", "#a3140f", "ICE COLD", "zero sugar", "SPARKLING"),
            ("perfume_rose", "thin", "#fdf0f2", "#f3cdd6", "#6d2140", "IN BLOOM", "eau de parfum", "FRAGRANCE"),
            ("gift", "sale", "#0f6fb8", "#35a0de", YELLOW, "GREAT SALE", "UP TO 70%", "ALL FLOORS"),
            ("bag", "thin", "#f5ede2", "#dcc3a4", "#5e2318", "CARRY ON", "made to last", "LEATHER"),
            ("matcha", "above", "#f1f5df", "#b9cf8b", PINE, "SIP SLOWLY", "stone ground", "MATCHA 抹茶"),
        ],
        [
            ("camera", "#dfe5ea", "#9fb0bf", INK, "SEE MORE", "full frame, half the weight", "CAMERAS"),
            ("burger", "#d8261c", "#f0592b", "#fff1c9", "STACKED", "double, with everything", "BURGERS"),
            ("sofa_green", "#f7efe1", "#e3cfae", PINE, "COME HOME", "to something softer", "FURNITURE"),
            ("headphones_red", "#12161f", "#39465e", WHITE, "HEAR IT ALL", "forty hours a charge", "AUDIO"),
        ],
        "FASHION BEAUTY DINING CINEMA BOOKS HOME SPORTS TOYS 美食 超市",
    ),
}

# Marks: ground, ink, sign and word. Without a sign the word fills the tile.
MARKS = {
    "japan": [
        (BLACK, YELLOW, "camera", "カメラ"), (WHITE, RED, "sun", "日の出"), (NAVY, WHITE, "watch", "時計"), (RED, WHITE, "", "百"), (WHITE, INK, "glasses", "眼鏡"), (GREEN, WHITE, "leaf", "茶"), (WHITE, BLUE, "wave", "海"), (ORANGE, WHITE, "cup", "珈琲"),
        (INK, WHITE, "note", "音楽"), (YELLOW, INK, "bolt", "家電"), (WHITE, GREEN, "cross", "くすり"), (PLUM, WHITE, "moon", "月"), (WHITE, ROSE, "flower", "花"), (SKY, WHITE, "book", "本"), (RED, YELLOW, "pad", "ゲーム"), (WHITE, INK, "", "靴"),
        (TEAL, WHITE, "drop", "化粧品"), (WHITE, ORANGE, "house", "家具"), (BLACK, WHITE, "shirt", "服"), (WINE, GOLD, "bottle", "お酒"), (WHITE, NAVY, "peak", "登山"), (LEAF, WHITE, "clover", "野菜"), (WHITE, RED, "fish", "鮮魚"), (BLUE, WHITE, "ball", "運動"),
        (ROSE, WHITE, "heart", "こども"), (WHITE, INK, "bag", "鞄"), (GOLD, INK, "crown", "宝石"), (INK, YELLOW, "star", "玩具"), (WHITE, TEAL, "arcs", "電話"), (RED, WHITE, "bowl", "麺"), (SAND, INK, "", "文具"), (NAVY, YELLOW, "", "24"),
    ],
    "china": [
        (RED, YELLOW, "", "福"), (WHITE, RED, "phone", "手机"), (BLACK, GOLD, "crown", "珠宝"), (GREEN, WHITE, "leaf", "茶"), (WHITE, NAVY, "glasses", "眼镜"), (ORANGE, WHITE, "bowl", "面"), (WHITE, ROSE, "drop", "美妆"), (BLUE, WHITE, "bolt", "数码"),
        (WINE, GOLD, "bottle", "名酒"), (WHITE, GREEN, "cross", "药房"), (INK, WHITE, "shirt", "服饰"), (YELLOW, RED, "star", "玩具"), (WHITE, INK, "watch", "钟表"), (TEAL, WHITE, "wave", "游泳"), (RED, WHITE, "bag", "超市"), (WHITE, ORANGE, "sun", "早餐"),
        (PLUM, WHITE, "note", "KTV"), (WHITE, BLUE, "book", "书城"), (NAVY, WHITE, "camera", "照相"), (WHITE, RED, "heart", "母婴"), (GOLD, WINE, "flower", "花店"), (WHITE, INK, "", "鞋"), (LEAF, WHITE, "clover", "鲜果"), (BLACK, WHITE, "ball", "运动"),
        (WHITE, TEAL, "house", "家居"), (RED, YELLOW, "", "火锅"), (SKY, WHITE, "arcs", "宽带"), (WHITE, PLUM, "moon", "睡眠"), (ORANGE, WHITE, "cup", "咖啡"), (WHITE, NAVY, "peak", "户外"), (PINE, GOLD, "", "金"), (WHITE, RED, "fish", "海鲜"),
    ],
    "korea": [
        (WHITE, NAVY, "bag", "백화점"), (ROSE, WHITE, "drop", "뷰티"), (INK, WHITE, "shirt", "패션"), (YELLOW, INK, "burger", "버거"), (WHITE, GREEN, "leaf", "녹차"), (BLUE, WHITE, "bolt", "전자"), (WHITE, RED, "cross", "약국"), (ORANGE, WHITE, "cup", "커피"),
        (BLACK, YELLOW, "star", "영화"), (WHITE, PLUM, "note", "노래"), (GREEN, WHITE, "book", "서점"), (WHITE, INK, "glasses", "안경"), (RED, WHITE, "heart", "키즈"), (NAVY, GOLD, "crown", "보석"), (WHITE, SKY, "wave", "사우나"), (TEAL, WHITE, "house", "리빙"),
        (WHITE, ORANGE, "bowl", "국밥"), (PLUM, WHITE, "pad", "게임"), (WHITE, INK, "watch", "시계"), (LEAF, WHITE, "clover", "유기농"), (INK, ROSE, "flower", "꽃집"), (WHITE, BLUE, "ball", "스포츠"), (GOLD, INK, "", "빵"), (WHITE, RED, "fish", "횟집"),
        (SKY, WHITE, "arcs", "통신"), (BLACK, WHITE, "camera", "사진"), (WHITE, TEAL, "peak", "등산"), (WINE, WHITE, "bottle", "와인"), (WHITE, ROSE, "", "떡"), (YELLOW, NAVY, "sun", "여행"), (NAVY, WHITE, "moon", "침구"), (RED, YELLOW, "", "24"),
    ],
    "singapore": [
        (RED, WHITE, "bag", "MART"), (WHITE, NAVY, "crown", "JEWEL"), (INK, WHITE, "shirt", "WEAR"), (GREEN, WHITE, "leaf", "TEA"), (WHITE, ORANGE, "cup", "KOPI"), (BLUE, WHITE, "bolt", "TECH"), (WHITE, ROSE, "drop", "BEAUTY"), (YELLOW, INK, "star", "TOYS"),
        (WHITE, RED, "cross", "PHARMA"), (NAVY, YELLOW, "book", "BOOKS"), (TEAL, WHITE, "wave", "SWIM"), (WHITE, INK, "glasses", "OPTIC"), (ORANGE, WHITE, "bowl", "NOODLE"), (WHITE, GREEN, "clover", "GREENS"), (BLACK, GOLD, "watch", "TIME"), (WHITE, BLUE, "ball", "SPORT"),
        (PLUM, WHITE, "note", "MUSIC"), (WHITE, TEAL, "house", "HOME"), (ROSE, WHITE, "heart", "KIDS"), (WHITE, INK, "camera", "PHOTO"), (WINE, WHITE, "bottle", "WINE"), (WHITE, RED, "fish", "SEAFOOD"), (SKY, WHITE, "arcs", "CONNECT"), (WHITE, PLUM, "flower", "FLORIST"),
        (INK, WHITE, "", "SPA"), (WHITE, ORANGE, "burger", "GRILL"), (PINE, WHITE, "peak", "HIKE"), (WHITE, NAVY, "moon", "SLEEP"), (GOLD, INK, "sun", "TRAVEL"), (WHITE, RED, "", "茶"), (BLUE, WHITE, "pad", "PLAY"), (RED, YELLOW, "", "鲜"),
    ],
}


def rgb(colour):
    return tuple(int(colour[i : i + 2], 16) for i in (1, 3, 5))


def lighter(colour, by):
    h, l, s = colorsys.rgb_to_hls(*(v / 255 for v in rgb(colour)))
    return tuple(round(255 * v) for v in colorsys.hls_to_rgb(h, min(max(l + by, 0), 1), s))


def ramp(size, top, foot):
    """A ground that goes from one tone to another."""
    line = Image.new("RGB", (1, 256))
    a, b = rgb(top), rgb(foot)
    for y in range(256):
        t = y / 255
        line.putpixel((0, y), tuple(round(p + (q - p) * t) for p, q in zip(a, b)))
    return line.resize(size, Image.BICUBIC)


def glow(sheet, middle, radius, tone, strength):
    """Light behind a thing."""
    mask = Image.new("L", sheet.size, 0)
    x, y = middle
    ImageDraw.Draw(mask).ellipse((x - radius, y - radius, x + radius, y + radius), fill=round(255 * strength))
    mask = mask.filter(ImageFilter.GaussianBlur(radius * 0.42))
    sheet.paste(Image.new("RGB", sheet.size, tone), (0, 0), mask)


def lay(sheet, stills, name, middle, room, shade=True, turn=0):
    """Put a thing into a room as large as it fits, with its shadow below it."""
    thing = Image.open(stills / f"{name}.png").convert("RGBA")
    if turn:
        thing = thing.rotate(turn, Image.BICUBIC, expand=True)
    thing = thing.crop(thing.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox())
    k = min(room[0] / thing.width, room[1] / thing.height)
    thing = thing.resize((round(thing.width * k), round(thing.height * k)), Image.LANCZOS)
    x, y = round(middle[0] - thing.width / 2), round(middle[1] - thing.height / 2)
    if shade:
        mask = Image.new("L", sheet.size, 0)
        foot = y + thing.height
        deep = thing.width * 0.07
        ImageDraw.Draw(mask).ellipse((x + thing.width * 0.08, foot - deep * 1.3, x + thing.width * 0.92, foot + deep * 0.7), fill=120)
        mask = mask.filter(ImageFilter.GaussianBlur(deep * 0.55))
        sheet.paste(Image.new("RGB", sheet.size, (10, 10, 16)), (0, 0), mask)
    sheet.paste(thing, (x, y), thing)


def written(draw, text, language, serif, corner, room, high, ink, right=False):
    """Words that begin or end at a place. Gives how high they are."""
    face, (a, b, c, d) = fitted(draw, text, language, serif, room, high)
    x = corner[0] - c if right else corner[0] - a
    draw.text((x, corner[1] - b), text, font=face, fill=ink)
    return d - b


def rays(sheet, middle, tone, count=22):
    draw = ImageDraw.Draw(sheet)
    far = sum(sheet.size)
    for k in range(count):
        a, b = (2 * math.pi * (k + t) / count for t in (0, 0.5))
        draw.polygon([middle, *((middle[0] + far * math.cos(t), middle[1] + far * math.sin(t)) for t in (a, b))], fill=tone)


def poster(stills, language, words):
    name, layout, top, foot, ink, head, small, last = words
    w, h = (v * FINE for v in POSTER)
    sheet = ramp((w, h), top, foot)
    draw = ImageDraw.Draw(sheet)
    if layout == "above":
        glow(sheet, (w * 0.5, h * 0.60), w * 0.46, lighter(foot, 0.18), 0.85)
        lay(sheet, stills, name, (w * 0.5, h * 0.60), (w * 0.90, h * 0.54))
        centred(draw, head, language, False, (w / 2, h * 0.125), w * 0.86, h * 0.115, ink)
        centred(draw, small, language, False, (w / 2, h * 0.235), w * 0.70, h * 0.040, ink)
        centred(draw, last, language, False, (w / 2, h * 0.940), w * 0.62, h * 0.042, ink)
    elif layout == "thin":
        # Much air and a quiet hand, as costly things have it.
        glow(sheet, (w * 0.5, h * 0.46), w * 0.42, lighter(foot, 0.12), 0.8)
        lay(sheet, stills, name, (w * 0.5, h * 0.42), (w * 0.78, h * 0.62))
        centred(draw, head, language, True, (w / 2, h * 0.825), w * 0.80, h * 0.066, ink)
        draw.line((w * 0.42, h * 0.885, w * 0.58, h * 0.885), fill=ink, width=round(h * 0.003))
        centred(draw, f"{small}  {last}", language, False, (w / 2, h * 0.930), w * 0.66, h * 0.030, ink)
    elif layout == "upright":
        glow(sheet, (w * 0.40, h * 0.58), w * 0.46, lighter(foot, 0.10), 0.8)
        lay(sheet, stills, name, (w * 0.42, h * 0.66), (w * 0.98, h * 0.60))
        step = min(h * 0.62 / len(head), w * 0.23)
        for k, letter in enumerate(head):
            centred(draw, letter, language, True, (w * 0.845, h * 0.075 + step * (k + 0.5)), w * 0.20, step * 0.90, ink)
        written(draw, last, language, False, (w * 0.07, h * 0.065), w * 0.50, h * 0.055, ink)
        written(draw, small, language, False, (w * 0.07, h * 0.145), w * 0.34, h * 0.032, ink)
    elif layout == "bleed":
        # So near that it does not fit.
        glow(sheet, (w * 0.5, h * 0.45), w * 0.5, lighter(foot, 0.14), 0.7)
        lay(sheet, stills, name, (w * 0.52, h * 0.45), (w * 1.22, h * 0.86), turn=-7)
        band = Image.new("RGB", (w, round(h * 0.235)), ink)
        sheet.paste(band, (0, h - band.height))
        light = lighter(top, 0.05) if sum(rgb(ink)) < 380 else rgb(WINE)
        centred(draw, head, language, False, (w / 2, h * 0.855), w * 0.86, h * 0.085, light)
        centred(draw, f"{small}  {last}", language, False, (w / 2, h * 0.945), w * 0.70, h * 0.034, light)
    else:
        rays(sheet, (w * 0.5, h * 0.46), rgb(foot))
        lay(sheet, stills, name, (w * 0.5, h * 0.70), (w * 0.74, h * 0.46))
        centred(draw, head, language, False, (w / 2, h * 0.130), w * 0.90, h * 0.135, ink)
        draw.rounded_rectangle((w * 0.08, h * 0.245, w * 0.92, h * 0.385), h * 0.02, fill=ink)
        centred(draw, small, language, False, (w / 2, h * 0.315), w * 0.76, h * 0.095, top)
        centred(draw, last, language, False, (w / 2, h * 0.955), w * 0.50, h * 0.036, ink)
    return sheet.resize(POSTER, Image.LANCZOS)


def broad(stills, language, words, left):
    name, top, foot, ink, head, small, last = words
    w, h = (v * FINE for v in WIDE)
    sheet = ramp((h, w), top, foot).rotate(90, expand=True).resize((w, h))
    if not left:
        sheet = sheet.transpose(Image.FLIP_LEFT_RIGHT)
    draw = ImageDraw.Draw(sheet)
    x = w * (0.72 if left else 0.29)
    glow(sheet, (x, h * 0.52), h * 0.46, lighter(foot, 0.14), 0.85)
    lay(sheet, stills, name, (x, h * 0.53), (w * 0.50, h * 0.88))
    a = w * (0.055 if left else 0.56)
    written(draw, last, language, False, (a, h * 0.14), w * 0.30, h * 0.062, ink)
    high = written(draw, head, language, False, (a, h * 0.36), w * 0.40, h * 0.20, ink)
    written(draw, small, language, False, (a, h * 0.36 + high + h * 0.07), w * 0.36, h * 0.075, ink)
    return sheet.resize(WIDE, Image.LANCZOS)


def curve(at, count=80):
    return [at(k / count) for k in range(count)]


def sign(draw, what, x, y, r, ink, back):
    """A sign that a child could draw, r from its middle to its edge."""
    line = round(r * 0.20)

    def disc(cx, cy, s, fill):
        draw.ellipse((x + (cx - s) * r, y + (cy - s) * r, x + (cx + s) * r, y + (cy + s) * r), fill=fill)

    def ring(cx, cy, s, wide=line, tone=ink):
        draw.ellipse((x + (cx - s) * r, y + (cy - s) * r, x + (cx + s) * r, y + (cy + s) * r), outline=tone, width=round(wide))

    def box(x0, y0, x1, y1, fill=ink, round_=0.0):
        draw.rounded_rectangle((x + x0 * r, y + y0 * r, x + x1 * r, y + y1 * r), round_ * r, fill=fill)

    def shape(points, fill=ink):
        draw.polygon([(x + a * r, y + b * r) for a, b in points], fill=fill)

    def stroke(points, wide=line, tone=ink):
        points = [(x + a * r, y + b * r) for a, b in points]
        draw.line(points, fill=tone, width=round(wide), joint="curve")
        for a, b in (points[0], points[-1]):
            draw.ellipse((a - wide / 2, b - wide / 2, a + wide / 2, b + wide / 2), fill=tone)

    if what == "camera":
        box(-0.95, -0.50, 0.95, 0.72, round_=0.16)
        box(-0.38, -0.78, 0.38, -0.30, round_=0.10)
        disc(0, 0.10, 0.44, back)
        disc(0, 0.10, 0.26, ink)
    elif what == "sun":
        disc(0, 0, 0.46, ink)
        for k in range(12):
            a = math.pi * k / 6
            stroke([(0.62 * math.cos(a), 0.62 * math.sin(a)), (0.88 * math.cos(a), 0.88 * math.sin(a))], line * 0.75)
    elif what == "watch":
        box(-0.36, -1.0, 0.36, 1.0, round_=0.10)
        disc(0, 0, 0.72, back)
        ring(0, 0, 0.64)
        stroke([(0, -0.34), (0, 0), (0.24, 0.12)], line * 0.7)
    elif what == "glasses":
        for s in (-1, 1):
            ring(s * 0.50, 0.08, 0.42)
        stroke([(-0.12, 0.0), (0.12, 0.0)], line * 0.8)
    elif what == "leaf":
        edge = curve(lambda t: (0.62 * math.sin(math.pi * t) ** 1.0, -0.95 + 1.9 * t))
        shape([*edge, *[(-a, b) for a, b in reversed(edge)]])
        stroke([(0, -0.40), (0, 1.0)], line * 0.55, back)
        for k in range(3):
            stroke([(0, 0.55 - 0.40 * k), (0.32, 0.22 - 0.36 * k)], line * 0.40, back)
            stroke([(0, 0.55 - 0.40 * k), (-0.32, 0.22 - 0.36 * k)], line * 0.40, back)
    elif what == "wave":
        for k in range(3):
            stroke(curve(lambda t: (-0.95 + 1.9 * t, -0.48 + 0.48 * k + 0.16 * math.sin(4 * math.pi * t))))
    elif what == "cup":
        box(-0.72, -0.20, 0.44, 0.78, round_=0.22)
        ring(0.50, 0.20, 0.34)
        box(-0.72, -0.20, 0.44, 0.40)
        for k in (-0.42, -0.14, 0.14):
            stroke(curve(lambda t: (k + 0.07 * math.sin(2 * math.pi * t), -0.85 + 0.45 * t), 20), line * 0.5)
    elif what == "note":
        disc(-0.42, 0.60, 0.30, ink)
        disc(0.50, 0.42, 0.30, ink)
        stroke([(-0.19, 0.55), (-0.19, -0.70), (0.73, -0.86), (0.73, 0.40)], line * 0.7)
        shape([(-0.26, -0.78), (0.80, -0.96), (0.80, -0.60), (-0.26, -0.42)])
    elif what == "bolt":
        shape([(0.20, -1.0), (-0.62, 0.14), (-0.06, 0.14), (-0.22, 1.0), (0.64, -0.22), (0.06, -0.22)])
    elif what == "cross":
        box(-0.30, -0.90, 0.30, 0.90)
        box(-0.90, -0.30, 0.90, 0.30)
    elif what == "moon":
        disc(0, 0, 0.88, ink)
        disc(0.38, -0.24, 0.72, back)
    elif what == "flower":
        for k in range(6):
            a = math.pi * k / 3
            disc(0.52 * math.cos(a), 0.52 * math.sin(a), 0.36, ink)
        disc(0, 0, 0.26, back)
    elif what == "book":
        shape([(-0.95, -0.62), (-0.06, -0.42), (-0.06, 0.78), (-0.95, 0.56)])
        shape([(0.95, -0.62), (0.06, -0.42), (0.06, 0.78), (0.95, 0.56)])
    elif what == "pad":
        box(-1.0, -0.46, 1.0, 0.56, round_=0.48)
        box(-0.68, -0.05, -0.20, 0.11, back)
        box(-0.52, -0.21, -0.36, 0.27, back)
        disc(0.34, 0.16, 0.12, back)
        disc(0.62, -0.08, 0.12, back)
    elif what == "drop":
        shape(curve(lambda t: (0.66 * math.sin(2 * math.pi * t) * math.sin(math.pi * t) ** 1.1, -0.95 + 0.92 * (1 - math.cos(2 * math.pi * t))), 90))
    elif what == "house":
        shape([(0, -0.92), (1.0, -0.06), (-1.0, -0.06)])
        box(-0.68, -0.10, 0.68, 0.84)
        box(-0.18, 0.28, 0.18, 0.84, back)
    elif what == "shirt":
        shape([(-0.36, -0.82), (0.36, -0.82), (1.0, -0.42), (0.78, 0.04), (0.52, -0.08), (0.52, 0.88), (-0.52, 0.88), (-0.52, -0.08), (-0.78, 0.04), (-1.0, -0.42)])
        disc(0, -0.86, 0.26, back)
    elif what == "bottle":
        box(-0.36, -0.20, 0.36, 0.98, round_=0.12)
        box(-0.13, -0.98, 0.13, 0.0)
        shape([(-0.13, -0.42), (0.13, -0.42), (0.36, -0.04), (-0.36, -0.04)])
        box(-0.36, 0.18, 0.36, 0.60, back)
    elif what == "peak":
        shape([(-0.36, -0.72), (0.48, 0.72), (-1.0, 0.72)])
        shape([(0.40, -0.22), (1.0, 0.72), (-0.10, 0.72)])
        shape([(-0.36, -0.72), (-0.13, -0.32), (-0.36, -0.18), (-0.56, -0.32)], back)
    elif what == "clover":
        for a, b in ((0, -0.44), (-0.42, 0.10), (0.42, 0.10)):
            disc(a, b, 0.42, ink)
        stroke([(0, 0.0), (0.10, 0.92)], line * 0.7)
    elif what == "fish":
        edge = curve(lambda t: (-0.95 + 1.45 * t, 0.50 * math.sin(math.pi * t) ** 0.9))
        shape([*edge, *[(a, -b) for a, b in reversed(edge)]])
        shape([(0.30, 0.0), (0.98, -0.52), (0.98, 0.52)])
        disc(-0.58, -0.10, 0.09, back)
    elif what == "ball":
        disc(0, 0, 0.88, ink)
        stroke([(-0.88, 0), (0.88, 0)], line * 0.4, back)
        stroke([(0, -0.88), (0, 0.88)], line * 0.4, back)
        ring(-1.0, 0, 0.72, line * 0.4, back)
        ring(1.0, 0, 0.72, line * 0.4, back)
    elif what == "heart":
        shape(curve(lambda t: (0.056 * 16 * math.sin(2 * math.pi * t) ** 3, -0.056 * (13 * math.cos(2 * math.pi * t) - 5 * math.cos(4 * math.pi * t) - 2 * math.cos(6 * math.pi * t) - math.cos(8 * math.pi * t)))))
    elif what == "bag":
        box(-0.80, -0.36, 0.80, 0.88, round_=0.12)
        draw.arc((x - 0.42 * r, y - 0.94 * r, x + 0.42 * r, y + 0.10 * r), 180, 360, fill=ink, width=line)
        draw.arc((x - 0.34 * r, y - 0.30 * r, x + 0.34 * r, y + 0.38 * r), 0, 180, fill=back, width=round(line * 0.7))
    elif what == "crown":
        shape([(-0.92, 0.62), (-1.0, -0.52), (-0.42, 0.02), (0, -0.82), (0.42, 0.02), (1.0, -0.52), (0.92, 0.62)])
        box(-0.92, 0.70, 0.92, 0.88)
    elif what == "star":
        shape([((0.98 if k % 2 == 0 else 0.42) * math.sin(math.pi * k / 5), 0.06 - (0.98 if k % 2 == 0 else 0.42) * math.cos(math.pi * k / 5)) for k in range(10)])
    elif what == "arcs":
        for s in (0.34, 0.68, 1.02):
            draw.arc((x - s * r, y + (0.62 - s) * r, x + s * r, y + (0.62 + s) * r), 218, 322, fill=ink, width=line)
        disc(0, 0.62, 0.16, ink)
    elif what == "phone":
        box(-0.50, -0.96, 0.50, 0.96, round_=0.16)
        box(-0.36, -0.72, 0.36, 0.62, back)
        disc(0, 0.79, 0.08, back)
    elif what == "bowl":
        draw.pieslice((x - 0.95 * r, y - 0.85 * r, x + 0.95 * r, y + 0.95 * r), 0, 180, fill=ink)
        box(-0.34, 0.80, 0.34, 0.98)
        for k in (-0.36, 0.0, 0.36):
            stroke(curve(lambda t: (k + 0.07 * math.sin(2 * math.pi * t), -0.72 + 0.50 * t), 20), line * 0.55)
    elif what == "burger":
        draw.pieslice((x - 0.92 * r, y - 0.80 * r, x + 0.92 * r, y + 0.62 * r), 180, 360, fill=ink)
        box(-0.98, 0.04, 0.98, 0.26, round_=0.10)
        box(-0.90, 0.40, 0.90, 0.80, round_=0.20)
    else:
        raise ValueError(what)


def mark(language, words):
    back, ink, what, word = words
    w = MARK[0] * FINE * 2
    sheet = Image.new("RGB", (w, w), back)
    draw = ImageDraw.Draw(sheet)
    if what:
        sign(draw, what, w / 2, w * 0.40, w * 0.235, ink, back)
        centred(draw, word, language, False, (w / 2, w * 0.815), w * 0.78, w * 0.150, ink)
    else:
        centred(draw, word, language, False, (w / 2, w / 2), w * 0.80, w * 0.60, ink)
    return sheet.resize(MARK, Image.LANCZOS)


def ribbon(language, words):
    w, h = (v * FINE for v in RIBBON)
    sheet = Image.new("RGB", (w, h), "#111114")
    draw = ImageDraw.Draw(sheet)
    words = words.split()
    # All of one size, as the longest one has it.
    size = min(fitted(draw, t, language, False, w / len(words) * 0.80, h * 0.50)[0].size for t in words)
    face = font(language, False, size)
    for k, text in enumerate(words):
        a, _, c, _ = draw.textbbox((0, 0), text, font=face)
        x = w * (k + 0.5) / len(words)
        draw.text((x - (a + c) / 2, h * 0.5), text, font=face, fill=YELLOW, anchor="lm")
        r = h * 0.045
        x = w * k / len(words)
        for side in (0, w):
            draw.ellipse((x + side - r, h / 2 - r, x + side + r, h / 2 + r), fill=YELLOW)
    return sheet.resize(RIBBON, Image.LANCZOS)


def sheet(country, stills):
    language, upright, wide, line = POSTERS[country]
    marks = MARKS[country]
    assert (len(upright), len(wide), len(marks)) == (8, 4, 32), country
    whole = Image.new("RGB", (2048, 1024))
    for k, words in enumerate(upright):
        whole.paste(poster(stills, language, words), (256 * k, 0))
    for k, words in enumerate(wide):
        whole.paste(broad(stills, language, words, k % 2 == 0), (512 * k, 384))
    for k, words in enumerate(marks):
        whole.paste(mark(language, words), (128 * (k % 16), 672 + 128 * (k // 16)))
    whole.paste(ribbon(language, line), (0, 928))
    return whole.convert("RGBA")


def main():
    stills = Path(sys.argv[1])
    for country in sys.argv[2:] or POSTERS:
        path = OUT / f"{country}_posters.png"
        sheet(country, stills).save(path, optimize=True)
        print(country, path.stat().st_size >> 10, "KiB")


if __name__ == "__main__":
    main()
