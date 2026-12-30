cd /c/Temp2/Claude/eLamX2/.tmp/r-ui-d; git add -A web elamx-core docs README.md 2>/dev/null
git -c user.email=5680717+AndiMb@users.noreply.github.com -c user.name="Andreas Hauffe" -c core.safecrlf=false commit -q -m "$1" -m "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>" 2>/dev/null; git log --oneline -1; git status --short | head
