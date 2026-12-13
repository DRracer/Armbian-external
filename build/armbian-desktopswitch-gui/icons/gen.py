#!/usr/bin/env python3
"""Desktop icons for armbian-desktopswitch-gui: a picture of the layout of
each desktop (panels, dock, windows) on a tile in its colour. No logos."""
import sys, os
out = sys.argv[1]
W = 96

def tile(c1, c2, body):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{W}" viewBox="0 0 96 96">
<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity="0.18"/><stop offset="1" stop-color="#ffffff" stop-opacity="0.04"/></linearGradient></defs>
<rect x="4" y="4" width="88" height="88" rx="20" fill="url(#g)"/>
<rect x="4" y="4" width="88" height="44" rx="20" fill="url(#s)"/>
<rect x="16" y="20" width="64" height="48" rx="5" fill="#000" fill-opacity="0.22"/>
<g fill="#fff">{body}</g>
<rect x="40" y="70" width="16" height="4" rx="1" fill="#000" fill-opacity="0.22"/>
<rect x="32" y="74" width="32" height="3" rx="1.5" fill="#000" fill-opacity="0.22"/>
</svg>'''

def win(x, y, w, h, o=0.95):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill-opacity="{o}"/><rect x="{x}" y="{y}" width="{w}" height="3" rx="1" fill-opacity="0.55"/>'

# Screen: x 16..80, y 20..68.
L = {
 # Top bar, overview of windows, dash at the bottom.
 'gnome': ('#5b9bf0', '#1c5fc4', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/>' + win(22,30,16,12,0.8) + win(40,30,16,12,0.8) + win(58,30,16,12,0.8) + '<rect x="34" y="56" width="28" height="7" rx="3.5" fill-opacity="0.9"/>'),
 # Full-width bottom panel with a launcher, one window.
 'kde-plasma': ('#3cc0f5', '#0f78b8', win(24,26,40,26) + '<rect x="16" y="61" width="64" height="7" rx="1" fill-opacity="0.9"/><circle cx="21" cy="64.5" r="2.4" fill="#0f78b8"/><rect x="27" y="63" width="8" height="3" rx="1" fill="#0f78b8" fill-opacity="0.6"/>'),
 # Top panel, desktop icons, small dock at the bottom.
 'xfce': ('#6f87a6', '#3b4f6b', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/><rect x="20" y="28" width="6" height="6" rx="1"/><rect x="20" y="37" width="6" height="6" rx="1"/><rect x="20" y="46" width="6" height="6" rx="1"/>' + win(32,29,38,22) + '<rect x="36" y="58" width="24" height="7" rx="2" fill-opacity="0.9"/>'),
 # Bottom panel with menu and window list.
 'cinnamon': ('#e78a45', '#a8501d', win(22,26,46,26) + '<rect x="16" y="61" width="64" height="7" rx="1" fill-opacity="0.9"/><rect x="18" y="62.5" width="6" height="4" rx="1" fill="#a8501d"/><rect x="27" y="62.5" width="12" height="4" rx="1" fill="#a8501d" fill-opacity="0.5"/>'),
 # Top bar, tiled windows, floating dock.
 'cosmic': ('#9a73ff', '#5b2fd6', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/>' + win(20,28,27,25) + win(49,28,27,12) + win(49,42,27,11) + '<rect x="33" y="57" width="30" height="7" rx="3.5" fill-opacity="0.9"/>'),
 # Two panels, top and bottom.
 'mate': ('#8fb35a', '#55762e', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/>' + win(24,29,42,24) + '<rect x="16" y="64" width="64" height="4" rx="1" fill-opacity="0.9"/>'),
 # Top panel, side panel at the right.
 'budgie': ('#e56aa2', '#a3306a', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/>' + win(20,29,34,24) + '<rect x="60" y="24" width="20" height="44" rx="1" fill-opacity="0.75"/>'),
 # Bottom panel, launcher at the left.
 'lxqt': ('#40b3a6', '#1f7268', win(24,26,40,26) + '<rect x="16" y="62" width="64" height="6" rx="1" fill-opacity="0.9"/><rect x="18" y="63.5" width="4" height="3" rx="0.5" fill="#1f7268"/>'),
 # Large floating dock.
 'deepin': ('#7685d6', '#3f4fa3', win(24,26,48,24) + '<rect x="24" y="56" width="48" height="9" rx="4.5" fill-opacity="0.9"/>'),
 # Top bar and dock.
 'cutefish': ('#f07ab0', '#b23f78', '<rect x="16" y="20" width="64" height="3" rx="1" fill-opacity="0.9"/>' + win(26,27,44,24) + '<rect x="30" y="57" width="36" height="8" rx="4" fill-opacity="0.9"/>'),
 # Tiling: a grid of windows.
 'i3-wm': ('#62737c', '#2f3b41', '<rect x="16" y="20" width="64" height="3" rx="1" fill-opacity="0.9"/>' + win(18,25,29,41) + win(49,25,29,20) + win(49,47,29,19)),
 'xmonad': ('#9c4dcc', '#5a1f86', win(18,22,29,44) + win(49,22,29,21) + win(49,45,14,21) + win(64,45,14,21)),
 # Tiling with gaps and rounded windows.
 'hyprland': ('#22c7e0', '#0b6f87', '<rect x="20" y="22" width="56" height="3" rx="1.5" fill-opacity="0.9"/>' + '<rect x="20" y="28" width="26" height="37" rx="4"/><rect x="50" y="28" width="26" height="17" rx="4" fill-opacity="0.85"/><rect x="50" y="48" width="26" height="17" rx="4" fill-opacity="0.85"/>'),
 'bianbu': ('#e8645d', '#a9302a', '<rect x="16" y="20" width="64" height="4" rx="1" fill-opacity="0.9"/>' + win(24,29,42,24) + '<rect x="36" y="58" width="24" height="7" rx="3.5" fill-opacity="0.9"/>'),
 'default': ('#8a939b', '#4f575e', win(24,28,40,26) + '<rect x="16" y="62" width="64" height="6" rx="1" fill-opacity="0.9"/>'),
}

def phone(c1, c2):
    # Plasma Mobile: a phone, not a monitor.
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{W}" viewBox="0 0 96 96">
<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient></defs>
<rect x="4" y="4" width="88" height="88" rx="20" fill="url(#g)"/>
<rect x="32" y="14" width="32" height="68" rx="6" fill="#000" fill-opacity="0.25"/>
<g fill="#fff"><rect x="35" y="19" width="26" height="3" rx="1" fill-opacity="0.9"/>
<rect x="36" y="26" width="7" height="7" rx="2"/><rect x="45" y="26" width="7" height="7" rx="2"/><rect x="54" y="26" width="7" height="7" rx="2"/>
<rect x="36" y="36" width="7" height="7" rx="2"/><rect x="45" y="36" width="7" height="7" rx="2"/><rect x="54" y="36" width="7" height="7" rx="2"/>
<rect x="40" y="74" width="16" height="3" rx="1.5" fill-opacity="0.8"/></g></svg>'''

os.makedirs(out, exist_ok=True)
for name, (c1, c2, body) in L.items():
    open(f'{out}/{name}.svg', 'w').write(tile(c1, c2, body))
open(f'{out}/plasma-mobile.svg', 'w').write(phone('#3cc0f5', '#0f78b8'))
print(len(L) + 1, 'icons')
