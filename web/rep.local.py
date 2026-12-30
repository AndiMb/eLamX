import sys,re
def rep(p,*pairs,all=False):
    s=open(p,encoding='utf8').read()
    for a,b in pairs:
        n=s.count(a)
        if n<1 or (n>1 and not all): raise SystemExit(f'{p}: {n}x {a[:90]!r}')
        s=s.replace(a,b)
    open(p,'w',encoding='utf8',newline='\n').write(s)
