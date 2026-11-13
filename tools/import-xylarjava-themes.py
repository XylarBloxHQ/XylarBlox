#!/usr/bin/env python3
"""Port XylarJava palettes and theme treatments to Qt Quick design tokens."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import sys

source = Path(sys.argv[1] if len(sys.argv) > 1 else '/home/mrmariix/XylarJava')
root = Path(__file__).resolve().parents[1]
dest = root / 'assets/themes'
dest.mkdir(parents=True, exist_ok=True)

def rgb(value):
    return tuple(int(value[-6:][i:i+2],16)/255 for i in (0,2,4))

def mix(a,b,t):
    return '#' + ''.join(f'{round(x*(1-t)*255+y*t*255):02x}' for x,y in zip(rgb(a),rgb(b)))

def tokens(name,c):
    # Some upstream palettes omit the leading '#'.
    c={k:('#'+v if isinstance(v,str) and re.fullmatch('[0-9a-fA-F]{6}',v) else v) for k,v in c.items()}
    bg=c.get('Window',c.get('Base','#202336'))
    fg=c.get('WindowText',c.get('Text','#ffffff'))
    dark=sum(a*b for a,b in zip(rgb(bg),(.2126,.7152,.0722)))<.5
    panel=c.get('Base',bg)
    accent=c.get('Highlight',c.get('Link','#8daaff'))
    # Foreground/selection combinations in old QPalette files are sometimes
    # identical. Keep the source palette and choose legible icon colors in QML.
    return dict(bg=bg,sidebar=mix(bg,'#000000' if dark else '#ffffff',.10),panel=panel,
                subtle=c.get('Button',c.get('AlternateBase',mix(bg,fg,.10))),
                fg=fg,muted=mix(fg,bg,.28),edge=mix(bg,fg,.20),accent=accent,
                primary=accent,hero=mix(bg,accent,.17),danger='#f18a8a' if dark else '#a82b3b',
                dark=dark,radius=12,glass=False,background='',character='')

themes=[]
def add(id,name,c,**extra):
    t=dict(id=id,name=name,source='XylarJava',**tokens(name,c));t.update(extra);themes.append(t)
add('dark','XylarBlox Dark',{'Window':'#202336','Base':'#292d43','Button':'#343951','WindowText':'#f1f3fc','Highlight':'#8daaff'},primary='#5b7fe0',hero='#303c60',sidebar='#191c2d')
add('light','XylarBlox Light',{'Window':'#eff1f8','Base':'#ffffff','Button':'#e2e7f3','WindowText':'#22283e','Highlight':'#365fc7'},primary='#4268cb')
add('system','System',{'Window':'#f0f0f0','Base':'#ffffff','WindowText':'#202020','Highlight':'#308cc6'})
add('java-dark','Dark',{'Window':'#313131','Base':'#222222','Button':'#303030','WindowText':'#ffffff','Highlight':'#96db59'})
add('java-bright','Bright',{'Window':'#ffffff','Base':'#fafafa','Button':'#f9f9f9','WindowText':'#111111','Highlight':'#89cf54'})
add('java-fusion','Fusion',{'Window':'#efefef','Base':'#ffffff','Button':'#efefef','WindowText':'#000000','Highlight':'#308cc6'},radius=4)
add('java-win7aero','Windows 7 Aero',{'Window':'#e6f7fc','Base':'#ffffff','Button':'#dae7ee','WindowText':'#18232a','Highlight':'#2397e2'},radius=6,glass=True)
add('java-xylar-dark','Xylar Dark',{'Window':'#12141b','Base':'#1a1d27','Button':'#232736','WindowText':'#e9ebf3','Highlight':'#ff9a3c'},muted='#8e94a8',edge='#2c3142')
provenance=[]
for file in sorted((source/'community_themes').glob('*/theme.json')):
    # Borest's upstream JSON includes a literal tab; normalize metadata while
    # retaining the exact original file and its provenance separately.
    data=json.loads(file.read_text(),strict=False)
    slug=re.sub(r'[^a-z0-9]+','-',file.parent.name.lower()).strip('-')
    id='java-'+slug
    add(id,data.get('name',file.parent.name).strip(),data.get('colors',{}))
    theme=themes[-1]
    if slug.startswith('ore-ui') or slug=='steam-classic':theme['radius']=0
    if slug in ('fluent-dark','renoise','borest'):theme['radius']=4
    if slug=='liquid-glass':theme.update(glass=True,radius=16)
    # Picture themes: the window backdrop and the Home-only character scene
    # are read from the theme's own stylesheet, as XylarJava applies them.
    css=file.parent/'themeStyle.css'
    css=css.read_text() if css.exists() else ''
    background=re.search(r'QMainWindow#MainWindow[^{]*\{[^}]*url\(theme:([^)]+)\)',css)
    character=re.search(r'characterScene="true"\]\s*\{[^}]*url\(theme:([^)]+)\)',css)
    for key,match in (('background',background),('character',character)):
        if not match:continue
        name=match.group(1).strip()
        # The original Meimei keeps its existing resource names.
        target=name if slug=='meimei' else f'{slug}-{name}'
        shutil.copyfile(file.parent/'resources'/name,dest/target)
        theme[key]='qrc:/assets/themes/'+target
    originals=dest/'source'/slug; originals.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(file,originals/'theme.json')
    for name in ('theme.json.license','themeStyle.css','README.md'):
        if (file.parent/name).exists():shutil.copyfile(file.parent/name,originals/name)
    provenance.append(dict(id=id,path=str(file.relative_to(source)),sha256=hashlib.sha256(file.read_bytes()).hexdigest()))
(dest/'catalog.json').write_text(json.dumps(themes,ensure_ascii=False,indent=2)+'\n')
(dest/'SOURCE.json').write_text(json.dumps(dict(project='XylarJava',path=str(source),themes=provenance),indent=2)+'\n')
for name in ('COPYING.md','LICENSE'):
    if (source/name).exists():shutil.copyfile(source/name,dest/'XylarJava-LICENSE');break
print(f'Imported {len(themes)} themes ({len(provenance)} community themes, the XylarJava built-ins and two XylarBlox themes).')
