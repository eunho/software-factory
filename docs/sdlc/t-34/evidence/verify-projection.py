"""Check the route projection against an unchanged agent status and field variants."""
from pathlib import Path
exec(Path(__file__).with_name("statuses.py").read_text().split("sys.exit(main())")[0])
with tempfile.TemporaryDirectory() as tmp:
    p = Place(Path(tmp), git(SOURCE, "rev-parse", "origin/main"))
    path = "docs/sdlc/t-34/status.json"
    oid = git(SOURCE, "rev-parse", "76db1a3")
    p.at_commit("t-34", oid)
    source = git(SOURCE, "show", oid + ":" + path)
    def check():
        def read(binary, *args):
            code, out, _ = p.run(binary, *args)
            assert code == 0
            return json.loads(out)
        before = read(OLD, "route", "T-34")
        after = read(NEW, "route", "T-34")
        page = read(NEW, "api", "/api/ticket?instance=demo&ticket=T-34")
        assert page["status"] == before["status"]
        for key in ("outside", "proofs"):
            before["status"].pop(key)
        assert before == after
    check()
    print("unchanged branch status, exact API and route comparisons passed", 1)
    count = 0
    for left in [None, [], {}, False, "word", 5, json.loads(source)["outside"]]:
        for right in [None, [], {}, True, "word", 7, json.loads(source)["proofs"]]:
            value = dict(json.loads(source), outside=left, proofs=right, unrelated={"keep": 1})
            p.as_file("t-34", path, json.dumps(value))
            check()
            count += 1
    print("plain file pairs, exact API and route comparisons passed", count)
