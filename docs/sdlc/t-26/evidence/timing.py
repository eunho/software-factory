"""Measure the page request itself, excluding setup and cleanup."""
import pathlib, sys, time
path = pathlib.Path('docs/sdlc/t-26/prototype/orders.py').resolve()
scope = {'__file__': str(path)}
exec(compile(path.read_text().removesuffix('main()\n'), str(path), 'exec'), scope)
World = scope['World']
original = World.post
def timed(world, action, **body):
    start = time.monotonic()
    reply = original(world, action, **body)
    if action == 'ticket':
        world.say(f'HTTP {reply} after {time.monotonic() - start:.3f}s, alive at response: {world.alive()}')
    return reply
World.post = timed
sys.argv.append('cancel, dispatcher first, agent ignores hangup')
scope['main']()
