set -eu
# Repeat the replacement with no question record, as on upgrade.
sed '/^    assert leave(.*retry define.*)/c\
    record = home/"instances/shop/questions"/(q+".json")\
    record.unlink()\
    print("Removed record, retained queue item",q)
 /^    after=card()/a\
    assert not record.exists(), "offline leave created a question record"
' docs/sdlc/t-20/evidence/r3-route.sh | sh
