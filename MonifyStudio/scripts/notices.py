"""Collect registry package license files for Cargo's macOS and Windows graphs."""
import collections,json,pathlib,subprocess
ROOT=pathlib.Path(__file__).resolve().parents[1]
def run(*args):
    return subprocess.check_output(['cargo',*args],cwd=ROOT,text=True)
def collect(target, label):
    info=json.loads(run('metadata','--locked','--format-version','1','--filter-platform',target))
    tree=run('tree','--locked','-p','monify-studio','--target',target,'--edges','normal,build','--prefix','none','--format','{p}')
    linked={tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    notices=collections.defaultdict(list)
    aliased=json.loads((ROOT/'licenses'/'registry'/'sources.json').read_text())
    lines=[f'Monify · {label}', 'Sürüm sabitli kaynak bağlantıları ve paketlerde bulunan lisans bildirimleri.', 'Rustify ve rust-glass lisansları THIRD_PARTY_LICENSES dosyasında bulunur.','']
    packages=sorted(info['packages'],key=lambda row:(row['name'],row['version']))
    for row in packages:
        name,v=row['name'],row['version']
        if (name,'v'+v) not in linked or not row.get('source'):continue
        folder=pathlib.Path(row['manifest_path']).parent
        title=name+' '+v
        paths=sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(('LICENSE','LICENCE','NOTICE','COPYING','COPYRIGHT','UNLICENSE')))
        if row.get('license_file') and pathlib.Path(row['license_file']) not in paths:paths.append(pathlib.Path(row['license_file']))
        lines.append(f"{title}   {row.get('license') or 'bkz. dosya'}   https://crates.io/crates/{name}/{v}   https://static.crates.io/crates/{name}/{name}-{v}.crate")
        if not paths:
            for src,name in aliased.get(title,[]):
                paths.append(ROOT/'licenses'/'registry'/name)
                lines.append('    '+src)
        if not paths:
            lines.append('    Paket kökünde ayrı bir lisans metni bulunamadı. Kaynağa bakınız.')
            if title=='dispatch 0.2.0':
                lines.append('    Manifestte belirtilen yazar Steven Sheldon. Standart MIT koşulları https://opensource.org/license/mit')
        for f in paths:
            notices[f.read_text(errors='replace').strip()].append(f'{title} ({f.name})')
    lines.append('')
    for body,who in notices.items():
        lines.extend(['-'*72,', '.join(who),'',body,''])
    return '\n'.join(lines)

def main():
    mac = collect('aarch64-apple-darwin','macOS arm64')
    win = collect('x86_64-pc-windows-gnu','Windows x64')
    (ROOT/'licenses'/'Cargo-macOS.txt').write_text(mac)
    header = """Monify | Third-party notices
Rustify audio and CSS themes (modified), MIT. https://github.com/Davidonchik/rustify
rust-glass (modified, including UI icons), MIT OR Apache-2.0. https://github.com/MasterKPG/rust-glass
Symphonia libraries are unmodified. Their MPL 2.0 source archives are linked by version below.
For self_cell the Apache-2.0 option is used. Compound AND terms apply together.
Rust standard library notices are in Rust-COPYRIGHT.html.
Windows cross-build: LLVM-MinGW with MinGW-w64 14.0.0 and GCC 16.2.0 runtime libraries.
https://gcc.gnu.org/onlinedocs/libgcc/ and https://www.mingw-w64.org/
Inter (Windows), SIL OFL 1.1. https://github.com/google/fonts/tree/main/ofl/inter
System fonts are not bundled. Spotify Web Playback SDK is loaded separately at runtime.
https://developer.spotify.com/terms
"""
    local = [(ROOT/'licenses'/name).read_text() for name in
             ('Rustify-MIT.txt','rust-glass-MIT.txt','rust-glass-Apache.txt','LLVM.txt','MinGW.txt','MinGW-AUTHORS.txt','GCC-GPL-3.0.txt',
              'GCC-Runtime-Exception.txt','Inter-OFL.txt')]
    (ROOT/'THIRD_PARTY_LICENSES').write_text('\n'.join([header,*local,win,mac]))
    for label, content in [('Windows',win),('macOS',mac)]:
        print(label, content.count('https://static.crates.io/'), 'packages')
        lines = content.splitlines()
        for i,line in enumerate(lines):
            if 'Paket kökünde' in line:
                print('Missing text:', lines[i-1])

if __name__ == '__main__':
    main()
