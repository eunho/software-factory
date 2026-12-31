set -eu
sed '/^    assert cli(.queue.,.leave./c\
    record = ticket_file.parent.parent/"questions"/(q+".json")\
    record.unlink()
/^    print(.*only ticket changed/a\
    run_git("remote","set-url","origin",str(root/"missing.git"))\
    print("accepted offline",bool(cli("queue","leave",q,"--note","Old scope","--recommend","Stay small")))\
    print("written",record.exists(),card()["questions"])\
    run_git("remote","set-url","origin",str(remote))
' docs/sdlc/t-20/evidence/q265-ticket.sh | sh
