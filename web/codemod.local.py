import re,glob,io,os
done={}
for p in glob.glob('**/*.tsx',recursive=True):
    s=open(p,encoding='utf8').read(); o=s
    out=''; pos=0; n=0
    for m in re.finditer(r'<label\b([^>]*(?:=>[^>]*)*)>',s):
        if m.start()<pos: continue
        end=s.index('</label>',m.end()) if '</label>' in s[m.end():] else -1
        body=s[m.end():end]
        k=re.search(r'<(Quantity|SafeNumberInput)\b',body)
        if not k: continue
        cap=body[:k.start()]; ctl=body[k.start():]
        c=cap.strip(); 
        # balanced braces?
        if c.count('{')!=c.count('}') or c.count('(')!=c.count(')'):
            print('MANUAL',p,s[:m.start()].count('\n')+1); continue
        attrs=m.group(1)
        if re.fullmatch(r'\{(?:[^{}]|\{[^{}]*\})*\}',c): lab='label='+c
        elif re.fullmatch(r'<span[^>]*>.*</span>',c,re.S) and c.count('<span')==1:
            inner=re.sub(r'^<span[^>]*>|</span>$','',c).strip()
            cls=re.match(r'<span([^>]*)>',c).group(1).strip()
            if '\n' not in inner and re.fullmatch(r'<Sym[^>]*/>|\{t\("[^"]*"\)\}',inner):
                lab='label={'+inner+'}' if inner[0]=='<' else 'label='+inner
            else: lab='label={<>'+re.sub(r'\s*\n\s*',' ',inner)+'</>}'
        elif c and not re.search(r'[{}<>&]',c): lab='label="'+c+'"'
        elif c=='': print('NOCAP',p,s[:m.start()].count('\n')+1); continue
        else: lab='label={<>'+re.sub(r'\s*\n\s*',' ',c)+'</>}'
        lead=re.search(r'\n[ ]*$',cap)
        out+=s[pos:m.start()]+'<Field'+attrs+' '+lab+'>'+(lead.group(0) if lead else '')+ctl+'</Field>'
        pos=end+8; n+=1
    s=out+s[pos:]
    if s!=o:
        if 'import { Field }' not in s and not re.search(r'function Field\(',s):
            d=os.path.dirname(p).replace('\\','/')
            rel='./Field' if d=='components' else ('../Field' if d.startswith('components/') else '../components/Field')
            i=re.search(r'^import .*(?:Quantity|SafeNumberInput)";$',s,re.M)
            s=s[:i.start()]+'import { Field } from "%s";\n'%rel+s[i.start():]
        open(p,'w',encoding='utf8',newline='\n').write(s); print(p,n)
