"""Paint the shop signs of the four countries, one sheet for each.

    python tools/signs/build.py            write assets/runtime/signs/*.png

A sheet is 2048 by 1024 pixels. Its upper half holds 20 wide boards in four columns
and five rows, and its lower half 12 upright ones in a row. `signs.rs` and
`sign_at` in `boxes.wgsl` read them by the same numbers.

The letters are set in Noto Sans CJK and Noto Serif CJK (SIL Open Font License) as
the system has them. No shop here is a real one: the names say what is sold.
Needs Pillow.
"""
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/runtime/signs"
SANS = "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc"
SERIF = "/usr/share/fonts/google-noto-serif-cjk-vf-fonts/NotoSerifCJK-VF.ttc"
WIDTH, HEIGHT = 2048, 1024
WIDE, ROWS, UPRIGHT = 4, 5, 12
# Drawn larger and made smaller, so that edges are smooth.
FINE = 2

RED, DEEP, NAVY, SKY, GREEN, PINE = "#c3261d", "#8e1713", "#16305e", "#2a7cc0", "#17834e", "#1d4a37"
GOLD, YELLOW, CREAM, WHITE = "#f1c65a", "#f7cf2c", "#f3ead6", "#f6f5f0"
BLACK, WOOD, BROWN, PINK, ORANGE, TEAL, PLUM = "#1c1b1a", "#b98a58", "#4a2d1c", "#e2668d", "#e8772a", "#1b8a8c", "#5b2a5e"

# The words, a smaller line or nothing, the board, the letters, and `s` for serifs.
WORDS = {
    "japan": (
        "jp",
        [
            ("ラーメン 龍", "", RED, WHITE, "s"), ("居酒屋 まつり", "", BROWN, CREAM, "s"), ("寿司 海風", "", WHITE, NAVY, "s"), ("みどり薬局", "くすり・処方せん", WHITE, GREEN, ""),
            ("ひまわりマート", "24時間営業", GREEN, YELLOW, ""), ("青空書店", "BOOKS", SKY, WHITE, ""), ("珈琲 月の音", "COFFEE", BLACK, WOOD, "s"), ("炭火焼肉 大将", "", BLACK, ORANGE, "s"),
            ("カラオケ 歌の森", "", PLUM, YELLOW, ""), ("東町不動産", "賃貸・売買", YELLOW, RED, ""), ("クリーニング白鳥", "", WHITE, SKY, ""), ("HAIR SORA", "美容室", CREAM, BLACK, ""),
            ("さくら歯科", "2F", WHITE, PINK, ""), ("花屋 花音", "FLOWERS", PINE, WHITE, "s"), ("ベーカリー麦", "焼きたてパン", WOOD, BROWN, ""), ("手打そば 山里", "", CREAM, BLACK, "s"),
            ("百円の店", "生活雑貨", RED, YELLOW, ""), ("ひかり整骨院", "", TEAL, WHITE, ""), ("進学塾 北星", "小・中・高", NAVY, WHITE, ""), ("松の湯", "", NAVY, WHITE, "s"),
        ],
        [
            ("ラーメン", YELLOW, RED, ""), ("居酒屋", RED, WHITE, "s"), ("カラオケ", PLUM, YELLOW, ""), ("くすり", WHITE, GREEN, ""), ("焼鳥", BLACK, ORANGE, "s"), ("歯科", WHITE, SKY, ""),
            ("質", NAVY, WHITE, ""), ("喫茶", BROWN, CREAM, "s"), ("英会話", ORANGE, WHITE, ""), ("寿司", WHITE, NAVY, "s"), ("酒場", GREEN, WHITE, ""), ("本", SKY, WHITE, ""),
        ],
    ),
    "china": (
        "sc",
        [
            ("老街面馆", "", DEEP, GOLD, "s"), ("川味火锅", "", RED, YELLOW, ""), ("康民大药房", "处方药・保健品", GREEN, WHITE, ""), ("好邻居便利店", "24小时", ORANGE, WHITE, ""),
            ("新风书店", "BOOKS", WHITE, NAVY, "s"), ("云雾茶庄", "", PINE, GOLD, "s"), ("美丽美发", "", BLACK, PINK, ""), ("东风宾馆", "", NAVY, GOLD, ""),
            ("鲜果时光", "新鲜水果", GREEN, YELLOW, ""), ("烟酒副食", "", RED, WHITE, ""), ("牛肉拉面", "", YELLOW, RED, ""), ("热气包子铺", "", RED, WHITE, "s"),
            ("爱牙口腔", "", WHITE, SKY, ""), ("明亮眼镜", "", SKY, WHITE, ""), ("手机维修", "贴膜・配件", NAVY, WHITE, ""), ("五金建材", "", SKY, YELLOW, ""),
            ("洁白洗衣", "", WHITE, TEAL, ""), ("快递驿站", "", TEAL, WHITE, ""), ("城西农贸市场", "", RED, GOLD, ""), ("江南酒家", "", DEEP, GOLD, "s"),
        ],
        [
            ("火锅", RED, YELLOW, "s"), ("面馆", DEEP, GOLD, "s"), ("药店", GREEN, WHITE, ""), ("宾馆", NAVY, GOLD, ""), ("茶楼", PINE, GOLD, "s"), ("网吧", SKY, WHITE, ""),
            ("超市", RED, WHITE, ""), ("足浴", PLUM, YELLOW, ""), ("烧烤", BLACK, ORANGE, ""), ("书店", WHITE, NAVY, "s"), ("酒家", DEEP, GOLD, "s"), ("棋牌", GREEN, YELLOW, ""),
        ],
    ),
    "korea": (
        "kr",
        [
            ("우리약국", "처방조제", WHITE, RED, ""), ("행복치킨", "호프", ORANGE, WHITE, ""), ("별밤 노래방", "", PLUM, YELLOW, ""), ("카페 봄날", "COFFEE", CREAM, BROWN, ""),
            ("한빛부동산", "전세・월세・매매", YELLOW, NAVY, ""), ("엄마손김밥", "", WHITE, GREEN, ""), ("24시 편의점", "", SKY, WHITE, ""), ("바른치과", "3F", WHITE, TEAL, ""),
            ("으뜸수학학원", "초・중・고", NAVY, WHITE, ""), ("은하미용실", "HAIR", PINK, WHITE, ""), ("번개 PC방", "", BLACK, YELLOW, ""), ("시장떡볶이", "", RED, WHITE, ""),
            ("참숯 삼겹살", "", BROWN, YELLOW, ""), ("할매국밥", "", RED, YELLOW, "s"), ("하얀세탁소", "", WHITE, SKY, ""), ("맑은안경", "", GREEN, WHITE, ""),
            ("꽃집 향기", "", PINE, WHITE, ""), ("새싹문구", "", YELLOW, RED, ""), ("튼튼정형외과", "물리치료", WHITE, NAVY, ""), ("빵 굽는 집", "", WOOD, BROWN, ""),
        ],
        [
            ("약국", WHITE, RED, ""), ("치킨", ORANGE, WHITE, ""), ("노래방", PLUM, YELLOW, ""), ("학원", NAVY, WHITE, ""), ("치과", WHITE, TEAL, ""), ("PC방", BLACK, YELLOW, ""),
            ("당구장", GREEN, WHITE, ""), ("호프", YELLOW, RED, ""), ("갈비", RED, WHITE, "s"), ("미용실", PINK, WHITE, ""), ("피부과", WHITE, SKY, ""), ("사우나", RED, YELLOW, ""),
        ],
    ),
    "singapore": (
        "sc",
        [
            ("KOPITIAM", "咖啡店", WHITE, RED, ""), ("LUCKY PHARMACY", "药房", GREEN, WHITE, ""), ("CHICKEN RICE", "海南鸡饭", RED, YELLOW, ""), ("GOLDEN BAKERY", "", WOOD, BROWN, "s"),
            ("CLINIC & SURGERY", "诊疗所", WHITE, NAVY, ""), ("PROVISION SHOP", "杂货店", YELLOW, RED, ""), ("LAUNDRY", "WASH & DRY", SKY, WHITE, ""), ("STAR TUITION", "PRIMARY / SECONDARY", NAVY, YELLOW, ""),
            ("HAIR STUDIO", "", BLACK, WHITE, ""), ("DENTAL CARE", "牙科", WHITE, TEAL, ""), ("BOOKS & STATIONERY", "", CREAM, NAVY, "s"), ("NASI LEMAK", "", GREEN, YELLOW, ""),
            ("DURIAN", "榴莲", YELLOW, PINE, ""), ("BAK KUT TEH", "肉骨茶", DEEP, GOLD, "s"), ("OPTICAL HOUSE", "眼镜", TEAL, WHITE, ""), ("ORCHID FLORIST", "", PLUM, WHITE, "s"),
            ("ROTI PRATA", "", ORANGE, WHITE, ""), ("MINIMART 24H", "", RED, WHITE, ""), ("SEAFOOD", "海鲜", NAVY, WHITE, ""), ("TEA HOUSE", "茶", PINE, GOLD, "s"),
        ],
        [
            ("茶", PINE, GOLD, "s"), ("KTV", PLUM, YELLOW, ""), ("BOOKS", CREAM, NAVY, "s"), ("HOTEL", NAVY, GOLD, ""), ("SPA", TEAL, WHITE, ""), ("CAFE", BROWN, CREAM, ""),
            ("药房", GREEN, WHITE, ""), ("CLINIC", WHITE, RED, ""), ("YOGA", PINK, WHITE, ""), ("SATAY", ORANGE, WHITE, ""), ("海鲜", RED, YELLOW, "s"), ("BAR", BLACK, ORANGE, ""),
        ],
    ),
}
# The faces of both collections, by language.
FACES = {"jp": 0, "kr": 1, "sc": 2}


def font(language, serif, size):
    face = ImageFont.truetype(SERIF if serif else SANS, size, index=FACES[language])
    face.set_variation_by_axes([900 if serif else 800])
    return face


def fitted(draw, text, language, serif, room, high):
    """The largest size at which some words fit."""
    size = int(high * 1.35)
    while True:
        face = font(language, serif, size)
        box = draw.textbbox((0, 0), text, font=face)
        if box[2] - box[0] <= room and box[3] - box[1] <= high or size < 10:
            return face, box
        size = int(size * 0.95)


def centred(draw, text, language, serif, middle, room, high, ink):
    face, (a, b, c, d) = fitted(draw, text, language, serif, room, high)
    draw.text((middle[0] - (a + c) / 2, middle[1] - (b + d) / 2), text, font=face, fill=ink)
    return c - a


def wide(size, words, language, luck):
    text, small, back, ink, serif = words
    w, h = size
    sheet = Image.new("RGB", size, back)
    draw = ImageDraw.Draw(sheet)
    style = luck.randrange(4)
    if style == 0:
        draw.rectangle((0, 0, w, h * 0.07), fill=ink)
        draw.rectangle((0, h * 0.93, w, h), fill=ink)
    elif style == 1:
        draw.rectangle((h * 0.05, h * 0.06, w - h * 0.05, h * 0.94), outline=ink, width=int(h * 0.035))
    elif style == 2:
        # A field with a sign of its own at one end.
        draw.rectangle((0, 0, h * 0.95, h), fill=ink)
        middle, r = (h * 0.475, h * 0.5), h * 0.31
        draw.ellipse((middle[0] - r, middle[1] - r, middle[0] + r, middle[1] + r), fill=back)
        centred(draw, text.strip()[0], language, serif, middle, r * 1.3, r * 1.15, ink)
    left = h * 1.05 if style == 2 else h * 0.16
    room = w - left - h * 0.16
    if small:
        share = 0.27
        centred(draw, small, language, False, (left + room * (1 - share / 2), h * 0.52), room * share * 0.94, h * 0.30, ink)
        room *= 1 - share - 0.03
    centred(draw, text.strip(), language, serif, (left + room / 2, h * 0.5), room, h * 0.62, ink)
    return sheet


def upright(size, words, language, luck):
    text, back, ink, serif = words
    w, h = size
    sheet = Image.new("RGB", size, back)
    draw = ImageDraw.Draw(sheet)
    if luck.randrange(2):
        edge = w * 0.05
        draw.rectangle((edge, edge, w - edge, h - edge), outline=ink, width=int(w * 0.035))
    # Letters below each other. A long sound turns with the line.
    letters = [text] if text == "PC방" else list(text)
    if text == "PC방":
        letters = ["PC", "방"]
    step = min(h * 0.9 / len(letters), w * 1.12)
    top = h / 2 - step * len(letters) / 2
    for k, letter in enumerate(letters):
        letter = {"ー": "｜"}.get(letter, letter)
        centred(draw, letter, language, serif, (w / 2, top + step * (k + 0.5)), w * 0.76, step * 0.80, ink)
    return sheet


def sheet(country):
    language, boards, blades = WORDS[country]
    assert len(boards) == WIDE * ROWS and len(blades) == UPRIGHT
    luck = random.Random(country)
    whole = Image.new("RGB", (WIDTH * FINE, HEIGHT * FINE))
    half = HEIGHT * FINE // 2
    for k, words in enumerate(boards):
        column, row = k % WIDE, k // WIDE
        x = [WIDTH * FINE * c // WIDE for c in (column, column + 1)]
        y = [half * r // ROWS for r in (row, row + 1)]
        whole.paste(wide((x[1] - x[0], y[1] - y[0]), words, language, luck), (x[0], y[0]))
    for k, words in enumerate(blades):
        x = [WIDTH * FINE * c // UPRIGHT for c in (k, k + 1)]
        whole.paste(upright((x[1] - x[0], half), words, language, luck), (x[0], half))
    return whole.resize((WIDTH, HEIGHT), Image.LANCZOS).convert("RGBA")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for country in WORDS:
        sheet(country).save(OUT / f"{country}.png", optimize=True)
        print(country, (OUT / f"{country}.png").stat().st_size >> 10, "KiB")


if __name__ == "__main__":
    main()
