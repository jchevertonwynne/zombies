import os, subprocess, sys
S = os.path.dirname(os.path.abspath(__file__))
names = sorted(os.listdir(f'{S}/tour-after-1'))
cache = {}
def raw(path):
    if path not in cache:
        out = path + '.bmp'
        subprocess.run(['sips', '-s', 'format', 'bmp', path, '--out', out], capture_output=True, check=True)
        data = open(out, 'rb').read()
        os.remove(out)
        cache[path] = data[54:] if len(data) > 54 else data
    return cache[path]
def d(a, b):
    x, y = raw(a), raw(b)
    if len(x) != len(y):
        return 999.0
    # mean abs diff on a 1/7 byte sample
    xs, ys = x[::7], y[::7]
    return sum(abs(p - q) for p, q in zip(xs, ys)) / len(xs)
rows = []
for n in names:
    r = []
    for b in (1, 2):
        for a in (1, 2):
            r.append(d(f'{S}/tour-before-{b}/{n}', f'{S}/tour-after-{a}/{n}'))
    nb = d(f'{S}/tour-before-1/{n}', f'{S}/tour-before-2/{n}')
    na = d(f'{S}/tour-after-1/{n}', f'{S}/tour-after-2/{n}')
    cache.clear()
    rows.append((n, min(r), nb, na))
    print(f'{n:34s} closest {min(r):7.3f}  before-vs-before {nb:7.3f}  after-vs-after {na:7.3f}', flush=True)
