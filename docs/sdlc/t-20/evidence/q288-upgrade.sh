set -eu
# As in q265-ticket, but the question predates the per-item record.
sed '/^    assert cli(.queue.,.leave./c\
    record = ticket_file.parent.parent/"questions"/(q+".json")\
    record.unlink()\
    print("Legacy item without record",q)
' docs/sdlc/t-20/evidence/q265-ticket.sh | sh
