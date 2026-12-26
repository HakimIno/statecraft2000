#!/usr/bin/env python3
"""Generate Tritone Bordered Vector SVG icons for Statecraft 2000 and bake the
runtime RGBA sprite sheet.

Style: crisp uniform dark outlines (#1E242B) with bright, harmonious tritone
editorial fills, subtle bottom/edge shade bands, and rich category-distinct
colours on a transparent 128x128 canvas.

Outputs:
  - assets/icons/<name>.svg         (68 standalone vector SVGs, 128x128)
  - assets/runtime/icons/icons.png  (1024x1152 RGBA sheet: 8 cols x 9 rows of 128x128)
  - site/public/icon.svg            (Statecraft 2000 bordered skyline icon)

Optional:
  python3 tools/icons/build.py --preview path/to/sheet.png
"""
from __future__ import annotations

import argparse
import os
import struct
import zlib
from pathlib import Path
from typing import Callable

ROOT = Path(__file__).resolve().parents[2]
SVG_DIR = ROOT / "assets" / "icons"
RUNTIME_PNG = ROOT / "assets" / "runtime" / "icons" / "icons.png"
SITE_ICON = ROOT / "site" / "public" / "icon.svg"

SIDE = 128
COLS = 8
ROWS = 9  # 8 * 9 = 72 slots for 68 icons

# Shared stroke styling for crisp bordered vector artwork
INK = "#1E242B"
ST = f'stroke="{INK}" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"'
ST_THIN = f'stroke="{INK}" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"'


def wrap_svg(body: str) -> str:
    """Wrap bordered tritone vector artwork in a standalone 128x128 SVG."""
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" '
        'width="128" height="128">\n'
        f"  {body.strip()}\n"
        "</svg>\n"
    )


# ---------------------------------------------------------------------------
# All 68 game icons (exact order of Icon::ALL in apps/client/src/ui/icons.rs)
# Tritone Bordered Vector style: crisp #1E242B outlines + varied vibrant fills.
# ---------------------------------------------------------------------------

def g_select() -> str:
    return f"""
  <circle cx="92" cy="30" r="9" fill="#FAD43B" {ST_THIN}/>
  <circle cx="105" cy="49" r="5" fill="#B8E2FF" {ST_THIN}/>
  <path d="M29 22 C29 18.5 33 16.5 36 18.5 L96 55 C99.5 57.2 98.5 62.6 94.4 63.6 L70 69.5 L83 97 C85 101.4 83.1 106.6 78.7 108.6 C74.3 110.6 69.1 108.7 67.1 104.3 L54 77 L37.5 93.5 C34.6 96.4 29 94.3 29 90.2 Z" fill="#52AEFA" {ST}/>
  <path d="M36 30 L74 53 L56 58 L36 77 Z" fill="#B8E2FF"/>
  <path d="M29 22 C29 18.5 33 16.5 36 18.5 L96 55 C99.5 57.2 98.5 62.6 94.4 63.6 L70 69.5 L83 97 C85 101.4 83.1 106.6 78.7 108.6 C74.3 110.6 69.1 108.7 67.1 104.3 L54 77 L37.5 93.5 C34.6 96.4 29 94.3 29 90.2 Z" fill="none" {ST}/>
    """


def g_road() -> str:
    return f"""
  <path d="M39 18 H89 L112 110 H16 Z" fill="#6F8399" {ST}/>
  <path d="M39 18 L16 110 H28 L48 18 Z" fill="#DCE6F0" {ST_THIN}/>
  <path d="M89 18 L112 110 H100 L80 18 Z" fill="#DCE6F0" {ST_THIN}/>
  <rect x="60" y="25" width="8" height="15" rx="3" fill="#FAD43B" {ST_THIN}/>
  <rect x="59" y="51" width="10" height="19" rx="3.5" fill="#FAD43B" {ST_THIN}/>
  <rect x="58" y="81" width="12" height="21" rx="4" fill="#FAD43B" {ST_THIN}/>
    """


def g_bulldozer() -> str:
    return f"""
  <path d="M23 48 C16 53 14 66 14 78 C14 88 18 96 25 98 H32 V48 Z" fill="#F28C28" {ST}/>
  <rect x="31" y="68" width="16" height="12" rx="3" fill="#D96E1A" {ST}/>
  <path d="M44 76 V34 C44 29.5 47.5 26 52 26 H79 C83 26 86.5 28.6 87.6 32.4 L95 58 H108 C112 58 115 61 115 65 V82 H44 Z" fill="#FAD43B" {ST}/>
  <path d="M44 72 H115 V82 H44 Z" fill="#E6AE1E" {ST_THIN}/>
  <path d="M53 35 V56 H83 L76 35 Z" fill="#B5E3FF" {ST_THIN}/>
  <rect x="39" y="84" width="76" height="23" rx="11.5" fill="#5D6F82" {ST}/>
  <circle cx="52" cy="95.5" r="5.5" fill="#FAD43B" {ST_THIN}/>
  <circle cx="77" cy="95.5" r="5.5" fill="#FAD43B" {ST_THIN}/>
  <circle cx="102" cy="95.5" r="5.5" fill="#FAD43B" {ST_THIN}/>
    """


def g_straight() -> str:
    return f"""
  <path d="M26 92 L92 26 L102 36 L36 102 Z" fill="#63B8FA" {ST}/>
  <circle cx="31" cy="97" r="16" fill="#FAD43B" {ST}/>
  <circle cx="31" cy="97" r="6" fill="#F5F8FC" {ST_THIN}/>
  <circle cx="97" cy="31" r="16" fill="#FAD43B" {ST}/>
  <circle cx="97" cy="31" r="6" fill="#F5F8FC" {ST_THIN}/>
    """


def g_curve() -> str:
    return f"""
  <path d="M23 96 C23 48 48 23 96 23 V39 C57 39 39 57 39 96 Z" fill="#46C7B8" {ST}/>
  <path d="M31 90 C31 53 53 31 90 31" fill="none" stroke="#E8FFFC" stroke-width="3.5" stroke-dasharray="7 6" stroke-linecap="round"/>
  <circle cx="31" cy="96" r="16" fill="#F06A5A" {ST}/>
  <circle cx="31" cy="96" r="6" fill="#FFF2F0" {ST_THIN}/>
  <circle cx="96" cy="31" r="16" fill="#F06A5A" {ST}/>
  <circle cx="96" cy="31" r="6" fill="#FFF2F0" {ST_THIN}/>
    """


def g_chain() -> str:
    return f"""
  <path d="M25 89 H43 C54 89 58 79 58 64 C58 42 67 25 85 25 H103 V39 H85 C74 39 70 49 70 64 C70 86 61 103 43 103 H25 Z" fill="#68B84E" {ST}/>
  <circle cx="27" cy="96" r="13.5" fill="#FAD43B" {ST}/>
  <circle cx="27" cy="96" r="5" fill="#FFF9DC" {ST_THIN}/>
  <circle cx="64" cy="64" r="12.5" fill="#9AD65C" {ST}/>
  <circle cx="64" cy="64" r="4.5" fill="#F5FBF0" {ST_THIN}/>
  <circle cx="101" cy="32" r="13.5" fill="#FAD43B" {ST}/>
  <circle cx="101" cy="32" r="5" fill="#FFF9DC" {ST_THIN}/>
    """


def g_over() -> str:
    return f"""
  <rect x="52" y="18" width="24" height="30" rx="5" fill="#8FA3B8" {ST}/>
  <rect x="52" y="70" width="24" height="40" rx="5" fill="#6F8399" {ST}/>
  <rect x="34" y="76" width="12" height="30" rx="3" fill="#DCE6F0" {ST_THIN}/>
  <rect x="82" y="76" width="12" height="30" rx="3" fill="#DCE6F0" {ST_THIN}/>
  <path d="M16 96 C37 96 42 50 64 50 C86 50 91 96 112 96 V76 C96 76 89 32 64 32 C39 32 32 76 16 76 Z" fill="#F59B38" {ST}/>
  <path d="M24 85 C40 85 45 41 64 41 C83 41 88 85 104 85" fill="none" stroke="#FFF4C2" stroke-width="4" stroke-dasharray="8 7" stroke-linecap="round"/>
    """


def g_grid() -> str:
    return f"""
  <rect x="20" y="20" width="88" height="88" rx="14" fill="#DCE6F5" {ST}/>
  <rect x="30" y="30" width="26" height="26" rx="5" fill="#6D89EB" {ST_THIN}/>
  <rect x="72" y="30" width="26" height="26" rx="5" fill="#6D89EB" {ST_THIN}/>
  <rect x="30" y="72" width="26" height="26" rx="5" fill="#6D89EB" {ST_THIN}/>
  <rect x="72" y="72" width="26" height="26" rx="5" fill="#6D89EB" {ST_THIN}/>
  <circle cx="64" cy="64" r="8" fill="#FAD43B" {ST_THIN}/>
    """


def g_round() -> str:
    return f"""
  <circle cx="64" cy="64" r="46" fill="#9E7CF5" {ST}/>
  <circle cx="64" cy="64" r="34" fill="none" stroke="#EFE8FF" stroke-width="3.8" stroke-dasharray="9 8"/>
  <circle cx="64" cy="64" r="22" fill="#68B84E" {ST}/>
  <circle cx="64" cy="64" r="10" fill="#A6E06B" {ST_THIN}/>
    """


def g_replace() -> str:
    return f"""
  <rect x="22" y="92" width="84" height="17" rx="7" fill="#FAD43B" {ST}/>
  <rect x="22" y="102" width="84" height="7" rx="3" fill="#E3AD1E"/>
  <rect x="22" y="92" width="84" height="17" rx="7" fill="none" {ST}/>
  <path d="M64 16 L102 55 H80 V80 C80 83.3 77.3 86 74 86 H54 C50.7 86 48 83.3 48 80 V55 H26 Z" fill="#F06459" {ST}/>
  <path d="M64 28 L84 48 H71 V78 H57 V48 H44 Z" fill="#FF9C94"/>
  <path d="M64 16 L102 55 H80 V80 C80 83.3 77.3 86 74 86 H54 C50.7 86 48 83.3 48 80 V55 H26 Z" fill="none" {ST}/>
    """


def g_twin() -> str:
    return f"""
  <rect x="57" y="26" width="14" height="76" rx="5" fill="#68B84E" {ST_THIN}/>
  <rect x="20" y="18" width="34" height="92" rx="10" fill="#58B4FA" {ST}/>
  <rect x="74" y="18" width="34" height="92" rx="10" fill="#46C7B8" {ST}/>
  <line x1="37" y1="30" x2="37" y2="98" stroke="#F5FAFF" stroke-width="5" stroke-dasharray="11 9" stroke-linecap="round"/>
  <line x1="91" y1="30" x2="91" y2="98" stroke="#F5FAFF" stroke-width="5" stroke-dasharray="11 9" stroke-linecap="round"/>
    """


def g_raise() -> str:
    return f"""
  <rect x="24" y="94" width="80" height="14" rx="6" fill="#DCE6F0" {ST}/>
  <path d="M64 20 L103 78 C105.2 81.2 102.9 86 99 86 H29 C25.1 86 22.8 81.2 25 78 Z" fill="#68B84E" {ST}/>
  <path d="M29 76 H99 L103 82 C104 84 102 86 99 86 H29 C26 86 24 84 25 82 Z" fill="#4E9938"/>
  <path d="M64 20 L103 78 C105.2 81.2 102.9 86 99 86 H29 C25.1 86 22.8 81.2 25 78 Z" fill="none" {ST}/>
  <path d="M64 35 L82 62 H46 Z" fill="#A6E06B"/>
    """


def g_angle() -> str:
    return f"""
  <path d="M24 102 L68 42 A74 74 0 0 1 94 102 Z" fill="#68B84E" {ST}/>
  <path d="M24 102 L54 61 A50 50 0 0 1 74 102 Z" fill="#A6E06B" {ST_THIN}/>
  <path d="M77 20 L89 29 L38 98 H108 V110 H24 C20 110 17.6 105.4 20 102 Z" fill="#FAD43B" {ST}/>
  <line x1="50" y1="110" x2="50" y2="103" {ST_THIN}/>
  <line x1="68" y1="110" x2="68" y2="101" {ST_THIN}/>
  <line x1="86" y1="110" x2="86" y2="103" {ST_THIN}/>
    """


def g_ruler() -> str:
    return f"""
  <rect x="14" y="38" width="100" height="52" rx="10" fill="#FAD43B" {ST}/>
  <rect x="16" y="76" width="96" height="12" rx="4" fill="#E8A81E"/>
  <rect x="14" y="38" width="100" height="52" rx="10" fill="none" {ST}/>
  <line x1="30" y1="38" x2="30" y2="55" {ST}/>
  <line x1="47" y1="38" x2="47" y2="64" {ST}/>
  <line x1="64" y1="38" x2="64" y2="55" {ST}/>
  <line x1="81" y1="38" x2="81" y2="64" {ST}/>
  <line x1="98" y1="38" x2="98" y2="55" {ST}/>
    """


def g_guides() -> str:
    return f"""
  <rect x="16" y="57" width="26" height="14" rx="6" fill="#58B4FA" {ST}/>
  <rect x="86" y="57" width="26" height="14" rx="6" fill="#58B4FA" {ST}/>
  <rect x="57" y="16" width="14" height="26" rx="6" fill="#9E7CF5" {ST}/>
  <rect x="57" y="86" width="14" height="26" rx="6" fill="#9E7CF5" {ST}/>
  <circle cx="64" cy="64" r="20" fill="#F5F8FC" {ST}/>
  <circle cx="64" cy="64" r="9" fill="#FAD43B" {ST_THIN}/>
    """


def g_homes() -> str:
    return f"""
  <rect x="82" y="24" width="14" height="26" rx="3" fill="#D95B43" {ST}/>
  <rect x="26" y="56" width="76" height="54" rx="7" fill="#FCE99C" {ST}/>
  <rect x="28" y="99" width="72" height="9" fill="#E8CC68"/>
  <rect x="26" y="56" width="76" height="54" rx="7" fill="none" {ST}/>
  <path d="M64 16 L112 56 C114.6 58.2 113 62.5 109.6 62.5 H18.4 C15 62.5 13.4 58.2 16 56 Z" fill="#EB6652" {ST}/>
  <rect x="52" y="74" width="24" height="36" rx="5" fill="#68B84E" {ST}/>
  <circle cx="69" cy="93" r="2.6" fill="#FAD43B"/>
  <rect x="34" y="73" width="12" height="15" rx="2.5" fill="#9AD6FF" {ST_THIN}/>
  <rect x="82" y="73" width="12" height="15" rx="2.5" fill="#9AD6FF" {ST_THIN}/>
    """


def g_mixed() -> str:
    return f"""
  <rect x="20" y="18" width="46" height="92" rx="8" fill="#9E7CF5" {ST}/>
  <rect x="22" y="98" width="42" height="10" fill="#7D5BD4"/>
  <rect x="20" y="18" width="46" height="92" rx="8" fill="none" {ST}/>
  <rect x="30" y="30" width="26" height="12" rx="3" fill="#D4ECFF" {ST_THIN}/>
  <rect x="30" y="50" width="26" height="12" rx="3" fill="#D4ECFF" {ST_THIN}/>
  <rect x="30" y="70" width="26" height="12" rx="3" fill="#FAD43B" {ST_THIN}/>
  <rect x="64" y="54" width="44" height="56" rx="7" fill="#46C7B8" {ST}/>
  <path d="M62 56 C62 50 66 46 72 46 H104 C108 46 112 50 112 56 V64 H62 Z" fill="#FAD43B" {ST}/>
  <rect x="75" y="74" width="22" height="18" rx="3.5" fill="#E8FFFC" {ST_THIN}/>
    """


def g_shops() -> str:
    return f"""
  <rect x="22" y="52" width="84" height="58" rx="8" fill="#6EC0FA" {ST}/>
  <rect x="24" y="99" width="80" height="9" fill="#4A9EE0"/>
  <rect x="22" y="52" width="84" height="58" rx="8" fill="none" {ST}/>
  <rect x="32" y="67" width="32" height="23" rx="4" fill="#EAF6FF" {ST_THIN}/>
  <line x1="48" y1="67" x2="48" y2="90" {ST_THIN}/>
  <rect x="73" y="67" width="23" height="43" rx="4" fill="#FAD43B" {ST_THIN}/>
  <path d="M24 18 H104 L112 44 A12 12 0 0 1 88 44 A12 12 0 0 1 64 44 A12 12 0 0 1 40 44 A12 12 0 0 1 16 44 Z" fill="#F06459" {ST}/>
  <path d="M44 18 L40 44 A12 12 0 0 0 64 44 L64 18 Z" fill="#FFF5F2" {ST_THIN}/>
  <path d="M84 18 L88 44 A12 12 0 0 0 112 44 L104 18 Z" fill="#FFF5F2" {ST_THIN}/>
    """


def g_industry() -> str:
    return f"""
  <circle cx="99" cy="19" r="8.5" fill="#EDF4FA" {ST_THIN}/>
  <circle cx="84" cy="24" r="6" fill="#DCE8F2" {ST_THIN}/>
  <rect x="84" y="30" width="21" height="42" rx="5" fill="#D95B43" {ST}/>
  <path d="M18 108 V54 C18 50.5 22 48.5 25 50.5 L49 64 V54 C49 50.5 53 48.5 56 50.5 L80 64 V54 C80 50.5 84 48.5 87 50.5 L110 62 V108 C110 110.2 108.2 112 106 112 H22 C19.8 112 18 110.2 18 108 Z" fill="#F29338" {ST}/>
  <rect x="20" y="100" width="88" height="10" fill="#D97821"/>
  <path d="M18 108 V54 C18 50.5 22 48.5 25 50.5 L49 64 V54 C49 50.5 53 48.5 56 50.5 L80 64 V54 C80 50.5 84 48.5 87 50.5 L110 62 V108 C110 110.2 108.2 112 106 112 H22 C19.8 112 18 110.2 18 108 Z" fill="none" {ST}/>
  <rect x="30" y="77" width="16" height="16" rx="3" fill="#FAD43B" {ST_THIN}/>
  <rect x="56" y="77" width="16" height="16" rx="3" fill="#FAD43B" {ST_THIN}/>
  <rect x="82" y="77" width="16" height="16" rx="3" fill="#FAD43B" {ST_THIN}/>
    """


def g_park() -> str:
    return f"""
  <rect x="81" y="72" width="14" height="38" rx="4" fill="#BA723A" {ST}/>
  <path d="M88 34 A22 22 0 0 1 108 62 A16 16 0 0 1 94 82 H74 A16 16 0 0 1 68 52 A22 22 0 0 1 88 34 Z" fill="#9AD65C" {ST}/>
  <rect x="41" y="68" width="16" height="42" rx="5" fill="#C97E42" {ST}/>
  <path d="M49 20 A26 26 0 0 1 73 48 A18 18 0 0 1 63 80 H35 A18 18 0 0 1 25 48 A26 26 0 0 1 49 20 Z" fill="#68B84E" {ST}/>
  <circle cx="42" cy="39" r="7" fill="#A6E06B"/>
  <rect x="20" y="104" width="88" height="8" rx="4" fill="#68B84E" {ST_THIN}/>
    """


def g_zones() -> str:
    return f"""
  <rect x="18" y="18" width="42" height="42" rx="9" fill="#68B84E" {ST}/>
  <rect x="68" y="18" width="42" height="42" rx="9" fill="#58B4FA" {ST}/>
  <rect x="18" y="68" width="42" height="42" rx="9" fill="#FAD43B" {ST}/>
  <rect x="68" y="68" width="42" height="42" rx="9" fill="#9E7CF5" {ST}/>
  <rect x="27" y="27" width="14" height="14" rx="3" fill="#A6E06B" {ST_THIN}/>
  <rect x="77" y="27" width="14" height="14" rx="3" fill="#B8E2FF" {ST_THIN}/>
  <rect x="27" y="77" width="14" height="14" rx="3" fill="#FFF0A8" {ST_THIN}/>
  <rect x="77" y="77" width="14" height="14" rx="3" fill="#DACBFF" {ST_THIN}/>
    """


def g_unzone() -> str:
    return f"""
  <path d="M22 44 V30 C22 25.6 25.6 22 30 22 H44" fill="none" stroke="{INK}" stroke-width="14" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M84 22 H98 C102.4 22 106 25.6 106 30 V44" fill="none" stroke="{INK}" stroke-width="14" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M106 84 V98 C106 102.4 102.4 106 98 106 H84" fill="none" stroke="{INK}" stroke-width="14" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M44 106 H30 C25.6 106 22 102.4 22 98 V84" fill="none" stroke="{INK}" stroke-width="14" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M22 44 V30 C22 25.6 25.6 22 30 22 H44 M84 22 H98 C102.4 22 106 25.6 106 30 V44 M106 84 V98 C106 102.4 102.4 106 98 106 H84 M44 106 H30 C25.6 106 22 102.4 22 98 V84"
        fill="none" stroke="#DCE6F0" stroke-width="7.5" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M46 37 L64 55 L82 37 L91 46 L73 64 L91 82 L82 91 L64 73 L46 91 L37 82 L55 64 L37 46 Z" fill="#F06459" {ST}/>
    """


def g_clinic() -> str:
    return f"""
  <rect x="20" y="20" width="88" height="88" rx="20" fill="#F2F7FC" {ST}/>
  <rect x="22" y="96" width="84" height="10" rx="4" fill="#D5E3F0"/>
  <rect x="20" y="20" width="88" height="88" rx="20" fill="none" {ST}/>
  <path d="M53 34 H75 V53 H94 V75 H75 V94 H53 V75 H34 V53 H53 Z" fill="#F05454" {ST}/>
    """


def g_hospital() -> str:
    return f"""
  <rect x="22" y="38" width="84" height="72" rx="8" fill="#EDF4FA" {ST}/>
  <rect x="24" y="99" width="80" height="9" fill="#D0DFED"/>
  <rect x="22" y="38" width="84" height="72" rx="8" fill="none" {ST}/>
  <rect x="42" y="18" width="44" height="24" rx="6" fill="#7DC2F7" {ST}/>
  <rect x="52" y="84" width="24" height="26" rx="4" fill="#58B4FA" {ST}/>
  <path d="M58 46 H70 V55 H79 V67 H70 V76 H58 V67 H49 V55 H58 Z" fill="#F05454" {ST_THIN}/>
  <rect x="31" y="54" width="11" height="12" rx="2" fill="#B8E2FF" {ST_THIN}/>
  <rect x="86" y="54" width="11" height="12" rx="2" fill="#B8E2FF" {ST_THIN}/>
    """


def g_layers() -> str:
    return f"""
  <path d="M64 68 L108 89 L64 110 L20 89 Z" fill="#68B84E" {ST}/>
  <path d="M64 44 L108 65 L64 86 L20 65 Z" fill="#58B4FA" {ST}/>
  <path d="M64 18 L108 39 L64 60 L20 39 Z" fill="#9E7CF5" {ST}/>
  <path d="M64 28 L88 39 L64 50 L40 39 Z" fill="#D6C4FF" {ST_THIN}/>
    """


def g_flag() -> str:
    return f"""
  <rect x="24" y="20" width="12" height="92" rx="5" fill="#DCE5EE" {ST}/>
  <circle cx="30" cy="20" r="8" fill="#FAD43B" {ST}/>
  <path d="M36 27 C54 19 69 24 81 30 C91 35 99 34 108 29 V74 C98 79 88 79 78 74 C66 68 53 66 36 73 Z" fill="#F25C78" {ST}/>
  <path d="M36 42 C53 36 67 40 79 46 C89 51 98 51 108 47 V58 C98 62 89 62 79 57 C67 51 53 48 36 53 Z" fill="#FFC2CE" {ST_THIN}/>
    """


def g_heights() -> str:
    return f"""
  <path d="M46 106 L86 38 C88 34.5 93 34.5 95 38 L114 106 Z" fill="#F5B84E" {ST}/>
  <path d="M14 106 L51 25 C53 20.8 59 20.8 61 25 L98 106 Z" fill="#DF8244" {ST}/>
  <path d="M56 23 L68 49 L60 45 L56 51 L52 45 L44 49 Z" fill="#F7FAFC" {ST_THIN}/>
  <path d="M90.5 36 L98 53 L92 50 L90.5 54 L88 50 L83 53 Z" fill="#F7FAFC" {ST_THIN}/>
  <rect x="14" y="96" width="100" height="14" rx="6" fill="#68B84E" {ST}/>
    """


def g_wheat() -> str:
    return f"""
  <rect x="60" y="42" width="8" height="70" rx="4" fill="#8CC44B" {ST_THIN}/>
  <path d="M64 16 C73 24 73 37 64 45 C55 37 55 24 64 16 Z" fill="#FAD43B" {ST}/>
  <path d="M68 58 C69 44 80 36 94 36 C94 50 83 58 68 58 Z" fill="#FAD43B" {ST}/>
  <path d="M60 58 C59 44 48 36 34 36 C34 50 45 58 60 58 Z" fill="#F2B429" {ST}/>
  <path d="M68 80 C69 66 80 58 94 58 C94 72 83 80 68 80 Z" fill="#F2B429" {ST}/>
  <path d="M60 80 C59 66 48 58 34 58 C34 72 45 80 60 80 Z" fill="#FAD43B" {ST}/>
  <path d="M68 102 C69 88 80 80 94 80 C94 94 83 102 68 102 Z" fill="#FAD43B" {ST}/>
  <path d="M60 102 C59 88 48 80 34 80 C34 94 45 102 60 102 Z" fill="#F2B429" {ST}/>
    """


def g_drop() -> str:
    return f"""
  <path d="M84 42 C95 57 104 68 104 80 A22 22 0 0 1 60 80 C60 68 73 57 84 42 Z" fill="#A6E3FF" {ST}/>
  <path d="M56 18 C74 43 88 59 88 77 A32 32 0 0 1 24 77 C24 59 38 43 56 18 Z" fill="#58B4FA" {ST}/>
  <path d="M37 76 A19 19 0 0 0 56 95" fill="none" stroke="#EAF7FF" stroke-width="6.5" stroke-linecap="round"/>
    """


def g_fish() -> str:
    return f"""
  <path d="M86 64 L112 38 C114.5 35.5 118 37.5 117.2 41 L111 64 L117.2 87 C118 90.5 114.5 92.5 112 90 Z" fill="#F57B4C" {ST}/>
  <path d="M52 34 C62 22 76 23 84 36 L66 44 Z" fill="#F59B38" {ST}/>
  <path d="M14 64 C28 41 48 33 68 35 C83 37 93 47 98 64 C93 81 83 91 68 93 C48 95 28 87 14 64 Z" fill="#40C4D9" {ST}/>
  <path d="M29 73 C47 85 72 85 87 73 C75 91 47 93 29 73 Z" fill="#D4F7FC"/>
  <path d="M14 64 C28 41 48 33 68 35 C83 37 93 47 98 64 C93 81 83 91 68 93 C48 95 28 87 14 64 Z" fill="none" {ST}/>
  <path d="M62 49 C68 56 68 72 62 79" fill="none" {ST_THIN}/>
  <circle cx="38" cy="57" r="7" fill="#FFFFFF" {ST_THIN}/>
  <circle cx="37" cy="57" r="3" fill="{INK}"/>
    """


def g_rocks() -> str:
    return f"""
  <path d="M52 54 L70 22 L98 18 L114 52 L110 108 H68 L62 68 Z" fill="#CBD6E2" {ST}/>
  <path d="M70 22 L98 18 L114 52 L85 57 Z" fill="#EDF3F8" {ST_THIN}/>
  <path d="M14 108 L26 68 L52 58 L72 75 L78 108 Z" fill="#8FA3B8" {ST}/>
  <path d="M26 68 L52 58 L46 82 L22 86 Z" fill="#B5C5D6" {ST_THIN}/>
    """


def g_pick() -> str:
    return f"""
  <path d="M59 35 L70 43 L34 104 C31.6 108 26.2 108.4 23 105.2 C19.8 102 20.2 96.6 24.2 94.2 Z" fill="#D9853B" {ST}/>
  <path d="M22 46 C44 17 80 15 108 33 C89 33 76 38 68 46 L56 37 C46 36 34 39 22 46 Z" fill="#6D89EB" {ST}/>
  <path d="M40 34 C56 23 78 23 95 30 C82 30 73 33 67 38 Z" fill="#C4D4FF"/>
  <path d="M22 46 C44 17 80 15 108 33 C89 33 76 38 68 46 L56 37 C46 36 34 39 22 46 Z" fill="none" {ST}/>
  <circle cx="63" cy="39" r="7.5" fill="#DCE6F5" {ST_THIN}/>
  <path d="M72 108 L80 84 L100 77 L114 92 L110 108 Z" fill="#FAD43B" {ST}/>
  <path d="M80 84 L100 77 L96 94 L76 97 Z" fill="#FFF0A8" {ST_THIN}/>
    """


def g_coal() -> str:
    return f"""
  <path d="M64 18 L85 31 L87 55 L66 65 L45 55 L47 30 Z" fill="#6C7F94" {ST}/>
  <path d="M64 18 L85 31 L65 40 L47 30 Z" fill="#BCCBD9" {ST_THIN}/>
  <path d="M32 66 L56 71 L63 93 L50 110 L22 108 L15 86 Z" fill="#54667A" {ST}/>
  <path d="M32 66 L56 71 L43 85 L22 82 Z" fill="#9BB0C4" {ST_THIN}/>
  <path d="M76 69 L101 64 L114 86 L106 108 L78 110 L68 91 Z" fill="#7D91A6" {ST}/>
  <path d="M76 69 L101 64 L95 82 L76 85 Z" fill="#CEDBE8" {ST_THIN}/>
    """


def g_coins() -> str:
    return f"""
  <path d="M24 72 C36 81 50 85 64 85 C78 85 92 81 104 72 V89 C104 100 86 109 64 109 C42 109 24 100 24 89 Z" fill="#E39D17" {ST}/>
  <path d="M24 46 C36 55 50 59 64 59 C78 59 92 55 104 46 V63 C104 74 86 83 64 83 C42 83 24 74 24 63 Z" fill="#F5B82E" {ST}/>
  <ellipse cx="64" cy="38" rx="40" ry="18" fill="#FAD43B" {ST}/>
  <ellipse cx="64" cy="38" rx="25" ry="10" fill="#FFF2A8" {ST_THIN}/>
    """


def g_people() -> str:
    return f"""
  <path d="M12 104 C12 83 19 71 33 71 C41 71 47 75 50 83 L45 104 Z" fill="#68B84E" {ST}/>
  <circle cx="31" cy="49" r="13" fill="#FFE0B8" {ST}/>
  <path d="M116 104 C116 83 109 71 95 71 C87 71 81 75 78 83 L83 104 Z" fill="#F2836B" {ST}/>
  <circle cx="97" cy="49" r="13" fill="#FFE0B8" {ST}/>
  <path d="M32 108 C32 82 44 68 64 68 C84 68 96 82 96 108 Z" fill="#58B4FA" {ST}/>
  <path d="M51 68 L64 85 L77 68 Z" fill="#EAF6FF" {ST_THIN}/>
  <circle cx="64" cy="39" r="18" fill="#FFE0B8" {ST}/>
    """


def g_pause() -> str:
    return f"""
  <rect x="26" y="22" width="28" height="84" rx="10" fill="#F59B38" {ST}/>
  <rect x="28" y="92" width="24" height="12" rx="4" fill="#D97C1E"/>
  <rect x="26" y="22" width="28" height="84" rx="10" fill="none" {ST}/>
  <rect x="74" y="22" width="28" height="84" rx="10" fill="#FAD43B" {ST}/>
  <rect x="76" y="92" width="24" height="12" rx="4" fill="#E3AD1E"/>
  <rect x="74" y="22" width="28" height="84" rx="10" fill="none" {ST}/>
    """


def g_play() -> str:
    return f"""
  <path d="M32 24 C32 18 38.6 14.5 43.8 17.8 L103 57 C107.6 60 107.6 68 103 71 L43.8 110.2 C38.6 113.5 32 110 32 104 Z" fill="#68B84E" {ST}/>
  <path d="M44 35 L84 62 L44 82 Z" fill="#A6E06B"/>
  <path d="M32 24 C32 18 38.6 14.5 43.8 17.8 L103 57 C107.6 60 107.6 68 103 71 L43.8 110.2 C38.6 113.5 32 110 32 104 Z" fill="none" {ST}/>
    """


def g_menu() -> str:
    return f"""
  <rect x="20" y="25" width="88" height="18" rx="8" fill="#58B4FA" {ST}/>
  <rect x="20" y="55" width="88" height="18" rx="8" fill="#4CC9A0" {ST}/>
  <rect x="20" y="85" width="88" height="18" rx="8" fill="#FAD43B" {ST}/>
    """


def g_close() -> str:
    return f"""
  <path d="M37 24 L64 51 L91 24 L104 37 L77 64 L104 91 L91 104 L64 77 L37 104 L24 91 L51 64 L24 37 Z" fill="#F05B52" {ST}/>
    """


def g_warning() -> str:
    return f"""
  <path d="M64 16 L113 102 C115.6 106.5 112.3 112 107 112 H21 C15.7 112 12.4 106.5 15 102 Z" fill="#FAD43B" {ST}/>
  <path d="M22 102 H106 L110 109 C109 111 107 112 105 112 H23 C21 112 19 111 18 109 Z" fill="#E3AD1E"/>
  <path d="M64 16 L113 102 C115.6 106.5 112.3 112 107 112 H21 C15.7 112 12.4 106.5 15 102 Z" fill="none" {ST}/>
  <rect x="57.5" y="47" width="13" height="32" rx="6.5" fill="{INK}"/>
  <circle cx="64" cy="94" r="7" fill="{INK}"/>
    """


def g_lock() -> str:
    return f"""
  <path d="M38 58 V44 A26 26 0 0 1 90 44 V58 H78 V44 A14 14 0 0 0 50 44 V58 Z" fill="#DCE6F0" {ST}/>
  <rect x="24" y="54" width="80" height="58" rx="14" fill="#FAD43B" {ST}/>
  <rect x="26" y="98" width="76" height="12" rx="5" fill="#E3AD1E"/>
  <rect x="24" y="54" width="80" height="58" rx="14" fill="none" {ST}/>
  <circle cx="64" cy="78" r="8" fill="{INK}"/>
  <rect x="60" y="80" width="8" height="16" rx="4" fill="{INK}"/>
    """


def g_economy() -> str:
    return f"""
  <rect x="16" y="98" width="96" height="12" rx="5" fill="#DCE6F0" {ST}/>
  <rect x="24" y="64" width="22" height="34" rx="5" fill="#58B4FA" {ST}/>
  <rect x="53" y="46" width="22" height="52" rx="5" fill="#68B84E" {ST}/>
  <rect x="82" y="26" width="22" height="72" rx="5" fill="#FAD43B" {ST}/>
  <path d="M26 44 L54 24 L74 32 L92 16" fill="none" stroke="{INK}" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M26 44 L54 24 L74 32 L92 16" fill="none" stroke="#F06459" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="92" cy="16" r="6" fill="#F06459" {ST_THIN}/>
    """


def g_works() -> str:
    return f"""
  <path d="M64 16 L112 46 H16 Z" fill="#FAD43B" {ST}/>
  <rect x="20" y="46" width="88" height="10" rx="3" fill="#E8A81E" {ST}/>
  <rect x="28" y="56" width="16" height="40" rx="2" fill="#F2F6FA" {ST}/>
  <rect x="56" y="56" width="16" height="40" rx="2" fill="#F2F6FA" {ST}/>
  <rect x="84" y="56" width="16" height="40" rx="2" fill="#F2F6FA" {ST}/>
  <rect x="16" y="96" width="96" height="14" rx="5" fill="#E87B46" {ST}/>
    """


def g_rivals() -> str:
    return f"""
  <rect x="16" y="74" width="32" height="36" rx="6" fill="#58B4FA" {ST}/>
  <rect x="48" y="56" width="32" height="54" rx="6" fill="#9E7CF5" {ST}/>
  <rect x="80" y="84" width="32" height="26" rx="6" fill="#4CC9A0" {ST}/>
  <path d="M64 14 L70.2 27.6 L85 29.5 L74.2 39.8 L77 54 L64 47 L51 54 L53.8 39.8 L43 29.5 L57.8 27.6 Z" fill="#FAD43B" {ST}/>
    """


def g_records() -> str:
    return f"""
  <rect x="24" y="20" width="80" height="92" rx="10" fill="#68B84E" {ST}/>
  <rect x="33" y="31" width="62" height="71" rx="5" fill="#F5F8FC" {ST_THIN}/>
  <rect x="47" y="14" width="34" height="18" rx="5" fill="#FAD43B" {ST}/>
  <circle cx="64" cy="23" r="3" fill="{INK}"/>
  <line x1="44" y1="49" x2="84" y2="49" {ST_THIN}/>
  <line x1="44" y1="64" x2="84" y2="64" {ST_THIN}/>
  <line x1="44" y1="79" x2="72" y2="79" {ST_THIN}/>
  <rect x="71" y="75" width="14" height="14" rx="3" fill="#58B4FA" {ST_THIN}/>
    """


def g_down() -> str:
    return f"""
  <rect x="24" y="20" width="80" height="14" rx="6" fill="#DCE6F0" {ST}/>
  <path d="M64 108 L25 50 C22.8 46.8 25.1 42 29 42 H99 C102.9 42 105.2 46.8 103 50 Z" fill="#58B4FA" {ST}/>
  <path d="M64 93 L46 66 H82 Z" fill="#B8E2FF"/>
  <path d="M64 108 L25 50 C22.8 46.8 25.1 42 29 42 H99 C102.9 42 105.2 46.8 103 50 Z" fill="none" {ST}/>
    """


def g_work() -> str:
    return f"""
  <path d="M46 40 V28 C46 23.6 49.6 20 54 20 H74 C78.4 20 82 23.6 82 28 V40" fill="none" stroke="{INK}" stroke-width="11" stroke-linecap="round"/>
  <path d="M46 40 V28 C46 23.6 49.6 20 54 20 H74 C78.4 20 82 23.6 82 28 V40" fill="none" stroke="#FAD43B" stroke-width="4.5" stroke-linecap="round"/>
  <rect x="18" y="38" width="92" height="70" rx="11" fill="#5D87EB" {ST}/>
  <rect x="20" y="96" width="88" height="10" rx="4" fill="#4369C7"/>
  <rect x="18" y="38" width="92" height="70" rx="11" fill="none" {ST}/>
  <path d="M18 49 C18 43 23 38 29 38 H99 C105 38 110 43 110 49 V64 H18 Z" fill="#FAD43B" {ST}/>
  <rect x="28" y="74" width="26" height="24" rx="4" fill="#4870D1" {ST_THIN}/>
  <rect x="74" y="74" width="26" height="24" rx="4" fill="#4870D1" {ST_THIN}/>
  <rect x="57" y="56" width="14" height="16" rx="4" fill="#F2F6FA" {ST_THIN}/>
    """


def g_material() -> str:
    return f"""
  <rect x="38" y="24" width="52" height="34" rx="6" fill="#F5AD42" {ST}/>
  <rect x="40" y="48" width="48" height="8" fill="#DB9226"/>
  <rect x="38" y="24" width="52" height="34" rx="6" fill="none" {ST}/>
  <rect x="16" y="66" width="46" height="34" rx="6" fill="#E87646" {ST}/>
  <rect x="18" y="90" width="42" height="8" fill="#C75C30"/>
  <rect x="16" y="66" width="46" height="34" rx="6" fill="none" {ST}/>
  <rect x="66" y="66" width="46" height="34" rx="6" fill="#D95B43" {ST}/>
  <rect x="68" y="90" width="42" height="8" fill="#B5432E"/>
  <rect x="66" y="66" width="46" height="34" rx="6" fill="none" {ST}/>
    """


def g_check() -> str:
    return f"""
  <circle cx="64" cy="64" r="46" fill="#68B84E" {ST}/>
  <circle cx="64" cy="64" r="35" fill="#A6E06B" {ST_THIN}/>
  <path d="M40 65 L56 81 L89 47" fill="none" stroke="{INK}" stroke-width="15" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M40 65 L56 81 L89 47" fill="none" stroke="#F7FBF8" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>
    """


def g_clock() -> str:
    return f"""
  <rect x="34" y="98" width="60" height="14" rx="6" fill="#FAD43B" {ST}/>
  <rect x="20" y="18" width="88" height="84" rx="18" fill="#68B84E" {ST}/>
  <circle cx="64" cy="60" r="31" fill="#F5F8FC" {ST}/>
  <line x1="64" y1="35" x2="64" y2="40" {ST_THIN}/>
  <line x1="64" y1="80" x2="64" y2="85" {ST_THIN}/>
  <line x1="39" y1="60" x2="44" y2="60" {ST_THIN}/>
  <line x1="84" y1="60" x2="89" y2="60" {ST_THIN}/>
  <path d="M64 43 V60 L77 67" fill="none" stroke="{INK}" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="64" cy="60" r="5" fill="#F06459" {ST_THIN}/>
    """


def g_dawn() -> str:
    return f"""
  <path d="M64 14 L84 35 H72 V46 H56 V35 H44 Z" fill="#F06459" {ST}/>
  <path d="M28 92 A36 36 0 0 1 100 92 Z" fill="#FAD43B" {ST}/>
  <path d="M43 92 A21 21 0 0 1 85 92 Z" fill="#F59B38" {ST_THIN}/>
  <rect x="14" y="94" width="100" height="16" rx="7" fill="#58B4FA" {ST}/>
    """


def g_sun() -> str:
    return f"""
  <g stroke="{INK}" stroke-width="9" stroke-linecap="round">
    <line x1="64" y1="16" x2="64" y2="26"/>
    <line x1="64" y1="102" x2="64" y2="112"/>
    <line x1="16" y1="64" x2="26" y2="64"/>
    <line x1="102" y1="64" x2="112" y2="64"/>
    <line x1="30" y1="30" x2="37" y2="37"/>
    <line x1="91" y1="91" x2="98" y2="98"/>
    <line x1="98" y1="30" x2="91" y2="37"/>
    <line x1="37" y1="91" x2="30" y2="98"/>
  </g>
  <g stroke="#FAD43B" stroke-width="4" stroke-linecap="round">
    <line x1="64" y1="16" x2="64" y2="26"/>
    <line x1="64" y1="102" x2="64" y2="112"/>
    <line x1="16" y1="64" x2="26" y2="64"/>
    <line x1="102" y1="64" x2="112" y2="64"/>
    <line x1="30" y1="30" x2="37" y2="37"/>
    <line x1="91" y1="91" x2="98" y2="98"/>
    <line x1="98" y1="30" x2="91" y2="37"/>
    <line x1="37" y1="91" x2="30" y2="98"/>
  </g>
  <circle cx="64" cy="64" r="29" fill="#FAD43B" {ST}/>
  <circle cx="64" cy="64" r="18" fill="#F59B38" {ST_THIN}/>
    """


def g_dusk() -> str:
    return f"""
  <path d="M64 47 L44 26 H56 V15 H72 V26 H84 Z" fill="#FF9BB5" {ST}/>
  <path d="M28 92 A36 36 0 0 1 100 92 Z" fill="#F26B8A" {ST}/>
  <path d="M43 92 A21 21 0 0 1 85 92 Z" fill="#F5A442" {ST_THIN}/>
  <rect x="14" y="94" width="100" height="16" rx="7" fill="#8E74EB" {ST}/>
    """


def g_moon() -> str:
    return f"""
  <path d="M74 20 A44 44 0 1 0 107 82 A37 37 0 0 1 74 20 Z" fill="#FAD43B" {ST}/>
  <circle cx="94" cy="36" r="8" fill="#FFF2A8" {ST_THIN}/>
  <circle cx="107" cy="56" r="5" fill="#B8E2FF" {ST_THIN}/>
    """


def g_cloud() -> str:
    return f"""
  <path d="M52 80 A19 19 0 0 1 52 42 A25 25 0 0 1 100 48 A17 17 0 0 1 98 80 Z" fill="#9ED8FF" {ST}/>
  <path d="M32 96 A22 22 0 0 1 31 52 A29 29 0 0 1 87 58 A20 20 0 0 1 85 96 Z" fill="#F5F9FC" {ST}/>
  <path d="M34 86 H84 C88 86 90 96 82 96 H34 C28 96 28 86 34 86 Z" fill="#DCECF8"/>
  <path d="M32 96 A22 22 0 0 1 31 52 A29 29 0 0 1 87 58 A20 20 0 0 1 85 96 Z" fill="none" {ST}/>
    """


def g_rain() -> str:
    return f"""
  <path d="M36 74 A20 20 0 0 1 35 34 A27 27 0 0 1 87 40 A18 18 0 0 1 85 74 Z" fill="#EBF5FC" {ST}/>
  <path d="M40 84 L32 107" stroke="{INK}" stroke-width="14" stroke-linecap="round"/>
  <path d="M65 84 L57 107" stroke="{INK}" stroke-width="14" stroke-linecap="round"/>
  <path d="M90 84 L82 107" stroke="{INK}" stroke-width="14" stroke-linecap="round"/>
  <path d="M40 84 L32 107" stroke="#52AEFA" stroke-width="7.5" stroke-linecap="round"/>
  <path d="M65 84 L57 107" stroke="#52AEFA" stroke-width="7.5" stroke-linecap="round"/>
  <path d="M90 84 L82 107" stroke="#52AEFA" stroke-width="7.5" stroke-linecap="round"/>
    """


def g_storm() -> str:
    return f"""
  <path d="M36 74 A20 20 0 0 1 35 34 A27 27 0 0 1 87 40 A18 18 0 0 1 85 74 Z" fill="#8EA3B8" {ST}/>
  <path d="M68 58 H88 L73 80 H87 L52 114 L60 86 H46 Z" fill="#FAD43B" {ST}/>
    """


def g_fog() -> str:
    return f"""
  <rect x="28" y="23" width="66" height="16" rx="8" fill="#EBF5FC" {ST}/>
  <rect x="14" y="47" width="100" height="16" rx="8" fill="#B8E0FF" {ST}/>
  <rect x="30" y="71" width="76" height="16" rx="8" fill="#DCEBF7" {ST}/>
  <rect x="14" y="95" width="58" height="16" rx="8" fill="#9ED0FA" {ST}/>
  <rect x="82" y="95" width="32" height="16" rx="8" fill="#EBF5FC" {ST}/>
    """


def g_snow() -> str:
    return f"""
  <path d="M36 74 A20 20 0 0 1 35 34 A27 27 0 0 1 87 40 A18 18 0 0 1 85 74 Z" fill="#F5FAFF" {ST}/>
  <circle cx="38" cy="93" r="9" fill="#8CE0FF" {ST}/>
  <circle cx="64" cy="105" r="9" fill="#EBF8FF" {ST}/>
  <circle cx="90" cy="93" r="9" fill="#8CE0FF" {ST}/>
    """


def g_continent() -> str:
    return f"""
  <circle cx="64" cy="64" r="47" fill="#68C2FA" {ST}/>
  <path d="M36 50 C40 37 54 32 68 36 C76 38 82 34 89 39 C96 45 97 58 90 67 C85 73 91 82 84 90 C78 97 65 94 57 97 C46 100 37 91 36 80 C35 72 29 70 29 61 C29 56 33 54 36 50 Z" fill="#68B84E" {ST}/>
  <path d="M46 70 L57 52 L66 65 L73 57 L82 70 Z" fill="#FFF7D6" {ST_THIN}/>
    """


def g_islands() -> str:
    return f"""
  <circle cx="64" cy="64" r="47" fill="#68C2FA" {ST}/>
  <path d="M29 49 C32 37 46 32 58 37 C64 40 63 50 56 54 C49 58 38 58 33 55 C29 53 28 51 29 49 Z" fill="#68B84E" {ST_THIN}/>
  <path d="M72 39 C79 33 91 36 93 45 C95 52 87 57 78 54 C71 52 67 44 72 39 Z" fill="#9AD65C" {ST_THIN}/>
  <path d="M33 78 C38 70 49 71 53 79 C55 86 48 93 40 92 C32 91 30 84 33 78 Z" fill="#9AD65C" {ST_THIN}/>
  <path d="M62 73 C70 65 86 67 93 76 C97 83 91 94 81 95 C72 96 65 90 62 84 C60 80 60 76 62 73 Z" fill="#68B84E" {ST_THIN}/>
    """


def g_inland_sea() -> str:
    return f"""
  <circle cx="64" cy="64" r="46" fill="#58B4FA" {ST}/>
  <circle cx="64" cy="64" r="24" fill="#B8E4FF"/>
  <path d="M77 20 A46 46 0 1 1 51 20 L57 42 A23 23 0 1 0 71 42 Z" fill="#68B84E" {ST}/>
    """


def g_peninsulas() -> str:
    return f"""
  <rect x="16" y="18" width="96" height="92" rx="18" fill="#68C2FA" {ST}/>
  <path d="M16 36 C16 26 24 18 34 18 H94 C104 18 112 26 112 36 V48 C108 53 106 72 101 87 C98 96 89 96 86 87 C83 73 82 54 76 54 C70 54 70 75 67 94 C65 104 54 104 52 94 C49 75 49 54 43 54 C37 54 38 69 35 82 C33 91 25 91 23 82 C20 68 20 53 16 48 Z" fill="#68B84E" {ST}/>
    """


def g_four_seas() -> str:
    return f"""
  <rect x="18" y="18" width="92" height="92" rx="18" fill="#58B4FA" {ST}/>
  <path d="M18 36 C18 26 26 18 36 18 H55 V44 L44 55 H18 Z" fill="#68B84E" {ST}/>
  <path d="M73 18 H92 C102 18 110 26 110 36 V55 H84 L73 44 Z" fill="#4CC9A0" {ST}/>
  <path d="M18 73 H44 L55 84 V110 H36 C26 110 18 102 18 92 Z" fill="#9AD65C" {ST}/>
  <path d="M84 73 H110 V92 C110 102 102 110 92 110 H73 V84 Z" fill="#FAD43B" {ST}/>
    """


def g_even() -> str:
    return f"""
  <rect x="20" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="52" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="84" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="20" y="54" width="24" height="54" rx="7" fill="#46C7B8" {ST}/>
  <rect x="52" y="54" width="24" height="54" rx="7" fill="#46C7B8" {ST}/>
  <rect x="84" y="54" width="24" height="54" rx="7" fill="#46C7B8" {ST}/>
    """


def g_uneven() -> str:
    return f"""
  <rect x="20" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="52" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="84" y="20" width="24" height="88" rx="7" fill="#E8F3F8" {ST}/>
  <rect x="20" y="20" width="24" height="88" rx="7" fill="#FAD43B" {ST}/>
  <rect x="52" y="80" width="24" height="28" rx="7" fill="#F06459" {ST}/>
  <rect x="84" y="52" width="24" height="56" rx="7" fill="#58B4FA" {ST}/>
    """


def g_few() -> str:
    return f"""
  <rect x="20" y="20" width="24" height="88" rx="7" fill="#F8ECE8" {ST}/>
  <rect x="52" y="20" width="24" height="88" rx="7" fill="#F8ECE8" {ST}/>
  <rect x="84" y="20" width="24" height="88" rx="7" fill="#F8ECE8" {ST}/>
  <rect x="20" y="82" width="24" height="26" rx="7" fill="#F06459" {ST}/>
  <rect x="52" y="72" width="24" height="36" rx="7" fill="#F59B38" {ST}/>
  <rect x="84" y="82" width="24" height="26" rx="7" fill="#F06459" {ST}/>
    """


def g_many() -> str:
    return f"""
  <rect x="20" y="20" width="24" height="88" rx="7" fill="#E8F6E6" {ST}/>
  <rect x="52" y="20" width="24" height="88" rx="7" fill="#E8F6E6" {ST}/>
  <rect x="84" y="20" width="24" height="88" rx="7" fill="#E8F6E6" {ST}/>
  <rect x="20" y="28" width="24" height="80" rx="7" fill="#68B84E" {ST}/>
  <rect x="52" y="20" width="24" height="88" rx="7" fill="#9AD65C" {ST}/>
  <rect x="84" y="28" width="24" height="80" rx="7" fill="#68B84E" {ST}/>
    """


def g_app_skyline() -> str:
    """Statecraft 2000 tritone bordered city skyline icon for site/app."""
    return f"""
  <rect x="16" y="54" width="28" height="58" rx="6" fill="#58B4FA" {ST}/>
  <rect x="24" y="66" width="12" height="9" rx="2" fill="#EAF6FF" {ST_THIN}/>
  <rect x="24" y="83" width="12" height="9" rx="2" fill="#FAD43B" {ST_THIN}/>
  <path d="M48 112 V22 C48 18.8 51.2 16.8 54.2 18 L81 28.8 C83.4 29.8 85 32 85 34.5 V112 Z" fill="#68B84E" {ST}/>
  <rect x="57" y="38" width="19" height="10" rx="2.5" fill="#FAD43B" {ST_THIN}/>
  <rect x="57" y="56" width="19" height="10" rx="2.5" fill="#F2FBF0" {ST_THIN}/>
  <rect x="57" y="74" width="19" height="10" rx="2.5" fill="#F2FBF0" {ST_THIN}/>
  <rect x="57" y="92" width="19" height="10" rx="2.5" fill="#FAD43B" {ST_THIN}/>
  <rect x="89" y="46" width="23" height="66" rx="6" fill="#9E7CF5" {ST}/>
  <rect x="95" y="58" width="11" height="9" rx="2" fill="#EFE8FF" {ST_THIN}/>
  <rect x="95" y="75" width="11" height="9" rx="2" fill="#FAD43B" {ST_THIN}/>
  <rect x="95" y="92" width="11" height="9" rx="2" fill="#EFE8FF" {ST_THIN}/>
    """


ICONS: list[tuple[str, Callable[[], str]]] = [
    ("select", g_select),
    ("road", g_road),
    ("bulldozer", g_bulldozer),
    ("straight", g_straight),
    ("curve", g_curve),
    ("chain", g_chain),
    ("over", g_over),
    ("grid", g_grid),
    ("round", g_round),
    ("replace", g_replace),
    ("twin", g_twin),
    ("raise", g_raise),
    ("angle", g_angle),
    ("ruler", g_ruler),
    ("guides", g_guides),
    ("homes", g_homes),
    ("mixed", g_mixed),
    ("shops", g_shops),
    ("industry", g_industry),
    ("park", g_park),
    ("zones", g_zones),
    ("unzone", g_unzone),
    ("clinic", g_clinic),
    ("hospital", g_hospital),
    ("layers", g_layers),
    ("flag", g_flag),
    ("heights", g_heights),
    ("wheat", g_wheat),
    ("drop", g_drop),
    ("fish", g_fish),
    ("rocks", g_rocks),
    ("pick", g_pick),
    ("coal", g_coal),
    ("coins", g_coins),
    ("people", g_people),
    ("pause", g_pause),
    ("play", g_play),
    ("menu", g_menu),
    ("close", g_close),
    ("warning", g_warning),
    ("lock", g_lock),
    ("economy", g_economy),
    ("works", g_works),
    ("rivals", g_rivals),
    ("records", g_records),
    ("down", g_down),
    ("work", g_work),
    ("material", g_material),
    ("check", g_check),
    ("clock", g_clock),
    ("dawn", g_dawn),
    ("sun", g_sun),
    ("dusk", g_dusk),
    ("moon", g_moon),
    ("cloud", g_cloud),
    ("rain", g_rain),
    ("storm", g_storm),
    ("fog", g_fog),
    ("snow", g_snow),
    ("continent", g_continent),
    ("islands", g_islands),
    ("inland_sea", g_inland_sea),
    ("peninsulas", g_peninsulas),
    ("four_seas", g_four_seas),
    ("even", g_even),
    ("uneven", g_uneven),
    ("few", g_few),
    ("many", g_many),
]

assert len(ICONS) == 68


def rasterize_svg(svg_bytes: bytes, size: int) -> bytes:
    """Rasterize SVG bytes into straight RGBA (size * size * 4 bytes) via librsvg + cairo."""
    import cairo
    import gi

    gi.require_version("Rsvg", "2.0")
    from gi.repository import Rsvg

    handle = Rsvg.Handle.new_from_data(svg_bytes)
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
    ctx = cairo.Context(surface)
    viewport = Rsvg.Rectangle()
    viewport.x = 0.0
    viewport.y = 0.0
    viewport.width = float(size)
    viewport.height = float(size)
    handle.render_document(ctx, viewport)
    surface.flush()

    buf = surface.get_data()
    out = bytearray(size * size * 4)
    # Cairo ARGB32 on little-endian is premultiplied BGRA. Convert to straight RGBA.
    for i in range(0, len(buf), 4):
        b, g, r, a = buf[i], buf[i + 1], buf[i + 2], buf[i + 3]
        if a == 0:
            continue
        if a == 255:
            out[i] = r
            out[i + 1] = g
            out[i + 2] = b
            out[i + 3] = 255
        else:
            out[i] = min(255, (r * 255 + a // 2) // a)
            out[i + 1] = min(255, (g * 255 + a // 2) // a)
            out[i + 2] = min(255, (b * 255 + a // 2) // a)
            out[i + 3] = a
    return bytes(out)


def write_png(path: Path, width: int, height: int, rgba: bytes) -> None:
    """Write a compact lossless 8-bit RGBA PNG (using Sub row filter)."""
    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    row = width * 4
    raw = bytearray((row + 1) * height)
    pos = 0
    for y in range(height):
        raw[pos] = 1
        pos += 1
        line = rgba[y * row : (y + 1) * row]
        raw[pos : pos + 4] = line[:4]
        for x in range(4, row):
            raw[pos + x] = (line[x] - line[x - 4]) & 0xFF
        pos += row
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    compressed = zlib.compress(bytes(raw), level=9)
    png_bytes = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", compressed)
        + chunk(b"IEND", b"")
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png_bytes)


def make_preview(path: Path, svgs: list[tuple[str, bytes]]) -> None:
    """Render a showcase sheet on dark UI cards with large (80px) + small (22px) icons."""
    from PIL import Image, ImageDraw

    cols = 10
    rows = (len(svgs) + cols - 1) // cols
    cell_w, cell_h = 136, 148
    pad = 24
    w = cols * cell_w + 2 * pad
    h = rows * cell_h + 2 * pad
    sheet = Image.new("RGBA", (w, h), (18, 20, 26, 255))
    draw = ImageDraw.Draw(sheet)

    for idx, (name, svg_bytes) in enumerate(svgs):
        col = idx % cols
        row = idx // cols
        x0 = pad + col * cell_w
        y0 = pad + row * cell_h
        draw.rounded_rectangle(
            [x0 + 4, y0 + 4, x0 + cell_w - 4, y0 + cell_h - 4],
            radius=12,
            fill=(28, 30, 39, 255),
            outline=(48, 52, 66, 255),
        )
        big = Image.frombytes("RGBA", (80, 80), rasterize_svg(svg_bytes, 80))
        small = Image.frombytes("RGBA", (22, 22), rasterize_svg(svg_bytes, 22))
        sheet.alpha_composite(big, (x0 + (cell_w - 80) // 2, y0 + 16))
        sheet.alpha_composite(small, (x0 + cell_w - 30, y0 + 104))
        draw.text((x0 + 12, y0 + 112), name, fill=(224, 230, 240, 255))

    path.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(path)


def main() -> None:
    parser = argparse.ArgumentParser(description="Build Statecraft 2000 SVG icons and runtime atlas.")
    parser.add_argument("--preview", type=Path, default=None, help="Optional showcase PNG output")
    args = parser.parse_args()

    SVG_DIR.mkdir(parents=True, exist_ok=True)
    sheet_w = COLS * SIDE
    sheet_h = ROWS * SIDE
    sheet = bytearray(sheet_w * sheet_h * 4)

    preview_items: list[tuple[str, bytes]] = []

    for idx, (name, fn) in enumerate(ICONS):
        svg_bytes = wrap_svg(fn()).encode("utf-8")
        (SVG_DIR / f"{name}.svg").write_bytes(svg_bytes)
        preview_items.append((name, svg_bytes))

        rgba = rasterize_svg(svg_bytes, SIDE)
        col = idx % COLS
        row = idx // COLS
        for y in range(SIDE):
            src_start = y * SIDE * 4
            dst_start = ((row * SIDE + y) * sheet_w + col * SIDE) * 4
            sheet[dst_start : dst_start + SIDE * 4] = rgba[src_start : src_start + SIDE * 4]

    write_png(RUNTIME_PNG, sheet_w, sheet_h, bytes(sheet))

    site_svg = wrap_svg(g_app_skyline()).encode("utf-8")
    SITE_ICON.write_bytes(site_svg)
    preview_items.append(("site_icon", site_svg))

    print(f"Wrote {len(ICONS)} SVGs to {SVG_DIR.relative_to(ROOT)}")
    print(f"Wrote {sheet_w}x{sheet_h} sprite sheet to {RUNTIME_PNG.relative_to(ROOT)} ({os.path.getsize(RUNTIME_PNG)} bytes)")
    print(f"Wrote app/site icon to {SITE_ICON.relative_to(ROOT)}")

    if args.preview:
        make_preview(args.preview, preview_items)
        print(f"Wrote preview contact sheet to {args.preview}")


if __name__ == "__main__":
    main()
