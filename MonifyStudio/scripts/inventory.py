"""Make an offline dependency/notice index from cargo metadata. Never runs build.rs."""
import argparse, csv, json, pathlib, collections
p=argparse.ArgumentParser()
p.add_argument('metadata')
p.add_argument('prefix')
args=p.parse_args()
data=json.loads(pathlib.Path(args.metadata).read_text())
packages={k['id']:k for k in data['packages']}
targets={k['id']:k for k in data['resolve']['nodes']}
def name(i):
    return packages[i]['name']+'@'+packages[i]['version']
direct=collections.defaultdict(set)
for i in data['workspace_members']:
    for dep in targets[i]['dependencies']:
        direct[dep].add(name(i))
keys=sorted(packages,key=lambda i:name(i).lower())
root=pathlib.Path(__file__).resolve().parents[1]/'docs'
with (root/(args.prefix+'-paketler.csv')).open('w', newline='') as f:
    out=csv.writer(f)
    out.writerow(['paket','sürüm','SPDX (beyan)','lisans dosyası','doğrudan kullanan çalışma alanı paketi','kaynak','depo','açıklama'])
    for i in keys:
        pkg=packages[i]
        licfile=pathlib.Path(pkg['license_file']).name if pkg.get('license_file') else ''
        out.writerow([pkg['name'], pkg['version'],pkg.get('license') or 'Dosyayı inceleyin', licfile, ', '.join(sorted(direct[i])),f"https://crates.io/crates/{pkg['name']}/{pkg['version']}" if pkg['source'] else 'workspace',pkg.get('repository') or '', ' '.join((pkg.get('description') or '').split())])
with (root/(args.prefix+'-lisanslar.tsv')).open('w', newline='') as f:
    out=csv.writer(f,delimiter='\t')
    out.writerow(['SPDX (alternatifler tek ifade)','paket sayısı','paketler'])
    for lic,n in collections.Counter(packages[i]['license'] or 'Dosyadan' for i in keys).most_common():
        out.writerow([lic,n,', '.join(name(i) for i in keys if (packages[i]['license'] or 'Dosyadan')==lic)])
print('Paketler',len(keys),'harici',sum(bool(packages[i]['source']) for i in keys),'lisans dosyası gerekenler',[name(i) for i in keys if not packages[i]['license']])
