"""Builds studio/index.html from head.html and app1-5.js.

The sample design (Jordi's own art) is NOT in this public repository. Put it at
studio/private/sample.svg (ignored by git) before building; without it the page
starts empty.
"""
import json, os
here = os.path.dirname(os.path.abspath(__file__))
P = lambda *a: os.path.join(here, *a)
h = open(P('head.html')).read()
h = h.replace('''      <div class="frow"><span>Machine speed</span>''', '''      <div class="frow"><span>Leave out stitches hidden under later layers</span><label class="switch"><input type="checkbox" id="ovIn"><i></i></label></div>
      <div class="frow"><span>Machine speed</span>''')
h = h.replace('<p>The hoop is your artboard. Fabric sets density, pull and underlay.</p>', '<p>The hoop is your artboard. Fabric is ZigZag’s preset: it sets density, pull and underlay.</p>')
js = ''.join(open(P(f'app{i}.js')).read() for i in range(1, 6))
js = js.replace('/*THREADS*/', json.dumps(json.load(open(P('threads.json'))), separators=(',', ':')))
sample = P('private', 'sample.svg')
js = js.replace('/*SAMPLE*/', json.dumps(open(sample).read()).replace('<', '\\u003c') if os.path.exists(sample) else '""')
out = h + '''<script src="https://cdnjs.cloudflare.com/ajax/libs/paper.js/0.12.17/paper-core.min.js"></script>
<script src="https://cdn.jsdelivr.net/npm/clipper-lib@6.4.2/clipper.js"></script>
<script>
''' + js + '''
</script>
</body></html>
'''
out = out.replace('<meta name="claude:search" content="', '<meta name="claude:search" content="Prototype 2: ZigZag\'s real stitch engine runs inside the page. ')
open(P('index.html'), 'w').write(out)
print('built', len(out), 'bytes', '(with sample)' if os.path.exists(sample) else '(no sample)')
