from pathlib import Path
source = Path(__file__).with_name('q325-answer.py').read_text()
start = source.index("    const tickets")
end = source.index("    const result",start)
source = source[:start] + r"""
    const bin = path.join(root,'bin');
    fs.mkdirSync(bin);
    const real = execFileSync('which',['git'],{encoding:'utf8'}).trim();
    const hook = path.join(bin,'git');
    fs.writeFileSync(hook,`#!/bin/sh
echo "$@" >> '${root}/git.log'
case "$*" in
  *merge-base*--is-ancestor*)
    if mkdir '${root}/once' 2>/dev/null; then
      '${binary}' queue create --destination human@demo --summary 'T-1 check' --ticket T-1 > '${root}/created' || exit 1
    fi;;
esac
exec '${real}' "$@"
`,{mode:0o755});
    f.env.PATH = bin+':'+f.env.PATH;
""" + source[end:]
source = source.replace('code = page', '''driver = driver.replace('body({page,', 'body({env, page,')
code = page''').replace("    console.log('merge',", """    console.log(fs.readFileSync(path.join(root,'git.log'),'utf8'));
    console.log(fs.readFileSync(path.join(root,'created'),'utf8'),(await f.due('human@demo')).status);
    console.log('merge',""")
exec(source)
