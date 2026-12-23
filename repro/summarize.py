from pathlib import Path
from collections import defaultdict
from statistics import median
from math import ceil
import sys
import csv

def parse(path):
    rows = []
    for line in path.read_text().splitlines():
        if line.startswith('TRACE '):
            _, kind, w, h, scratch, snapshot, allocated, reserved, submit, ready, rgb, window = line.split()
            rows.append(dict(kind=kind, w=int(w), h=int(h), scratch=int(scratch), snapshot=int(snapshot), allocated=int(allocated), reserved=int(reserved), submit=int(submit)/1e6, ready=int(ready)/1e6, rgb=rgb, window=int(window)))
    assert rows and rows[-1]['kind'] == 'closed', path
    assert rows[-1]['scratch'] == 0 and rows[-1]['snapshot'] == 0
    return rows

def timing(samples):
    return round(median(samples), 3), round(sorted(samples)[ceil(.95 * len(samples))-1], 3)

directory = Path(sys.argv[1])
measurements = defaultdict(list)
memory = []
runs = []
for path in sorted(directory.glob('*.log')):
    iteration, variant, scenario = path.stem.split('-')
    rows = parse(path)
    width = int(scenario[6:]) if scenario.startswith('budget') else 3840 if scenario == 'under' else 4096
    height = 2160 if width == 4096 else width*9//16
    plane = width * height * 8
    active = 2 * plane
    retained = active if variant == 'before' or width <= 3840 else plane
    assert all((r['w'], r['h']) == (width,height) for r in rows)
    if scenario in ['dual','under']:
        windows = list(dict.fromkeys(r['window'] for r in rows))
        assert len(windows) == (2 if scenario == 'dual' else 1)
        for i, window in enumerate(windows):
            shown = [r for r in rows if r['window'] == window and r['kind'] != 'closed']
            effects = [r for r in shown if r['kind'] == 'effect']
            assert len(effects) == 4 and all(r['scratch']==active+i*retained for r in effects), path
            assert 'bfbfbf' in {r['rgb'] for r in effects}, path
            assert shown[-1]['kind']=='unchanged' and shown[-1]['scratch']==(i+1)*retained, path
            assert 'ffffff' in {r['rgb'] for r in shown[shown.index(effects[-1])+1:]}, path
        settled = next(r for r in reversed(rows) if r['kind']!='closed')
        memory.append([iteration,variant,scenario,max(r['allocated'] for r in rows),settled['allocated'],settled['scratch'],max(r['reserved'] for r in rows),settled['reserved'],rows[-1]['allocated']])
    else:
        shown = [r for r in rows if r['kind'] in ('effect','plain')]
        first = next(i for i,r in enumerate(shown) if r['kind']=='effect')
        shown = shown[first:]
        effect = [r for r in shown if r['kind']=='effect']
        assert len(effect)==24, (path,len(effect))
        assert all(r['scratch']==active for r in effect), (path,active,[r['scratch'] for r in effect])
        plain = [r['scratch'] for r in shown if r['kind']=='plain']
        assert all(scratch == retained for scratch in plain), path
        samples = [r['ready'] for r in effect][4:]
        if scenario != 'steady':
            assert all((shown[i]['kind'],shown[i+1]['kind']) == ('effect','plain') for i in range(0,48,2))
            pairs = [shown[i]['ready']+shown[i+1]['ready'] for i in range(8,48,2)]
            measurements[scenario+'-pair',variant].extend(pairs)
            runs.append([iteration,variant,scenario+'-pair',len(pairs),*timing(pairs)])
        measurements[scenario,variant].extend(samples)
        runs.append([iteration,variant,scenario,len(samples),*timing(samples)])

def write(name, header, data):
    with (directory/name).open('w',newline='') as f:
        out=csv.writer(f)
        out.writerow(header.split())
        out.writerows(data)

write('runs.csv','round variant scenario n median_ms p95_ms',runs)
write('memory.csv','round variant scenario peak_allocated settled_allocated settled_effect_textures peak_reserved settled_reserved closed_allocated',memory)
write('timing.csv','scenario variant n median_ms p95_ms',[[*key,len(values),*timing(values)] for key,values in sorted(measurements.items())])
print((directory/'memory.csv').read_text(),(directory/'timing.csv').read_text(),sep='')
