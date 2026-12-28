"""Collect registry package license files for Cargo's current macOS graph."""
import collections,json,pathlib,subprocess
ROOT=pathlib.Path(__file__).resolve().parents[1]
def run(*args):
    return subprocess.check_output(['cargo',*args],cwd=ROOT,text=True)
def main():
    info=json.loads(run('metadata','--locked','--format-version','1','--filter-platform','aarch64-apple-darwin'))
    tree=run('tree','--locked','-p','monify-studio','--target','aarch64-apple-darwin','--edges','normal','--prefix','none','--format','{p}')
    linked={tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    notices=collections.defaultdict(list)
    aliased=json.loads((ROOT/'licenses'/'registry'/'sources.json').read_text())
    lines=['Monify Studio · macOS arm64', 'Sürüm sabitli kaynak bağlantıları ve paketlerde bulunan lisans bildirimleri.', 'Yerel Rustify ve rust-glass lisansları aynı klasördeki ayrı dosyalarda bulunur.','']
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
    (ROOT/'licenses'/'Cargo-macOS.txt').write_text('\n'.join(lines))
if __name__=='__main__':main()
