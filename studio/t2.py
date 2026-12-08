import os
from playwright.sync_api import sync_playwright
import os
HERE=os.path.dirname(os.path.abspath(__file__))
PAPER=os.environ.get('PAPER_JS','')
CLIP=os.environ.get('CLIPPER_JS','')
ROOT=HERE+'/'
def serve(r):
  path=ROOT+r.request.url.split('://',1)[1].split('/',1)[1].split('?')[0]
  if not os.path.isfile(path): return r.fulfill(status=404, body='nf')
  ct={'.html':'text/html','.js':'application/javascript','.wasm':'application/wasm'}.get(os.path.splitext(path)[1],'application/octet-stream')
  r.fulfill(path=path, content_type=ct)
def run(script, w=1440, h=900, wait_plan=True):
  with sync_playwright() as p:
    b=p.chromium.launch(); ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=1); pg=ctx.new_page()
    logs=[]
    pg.on('console', lambda m: logs.append(f'{m.type}: {m.text}'))
    pg.on('pageerror', lambda e: logs.append(f'PAGEERROR: {e}'))
    ctx.route('**/paper-core.min.js', lambda r: r.fulfill(path=PAPER, content_type='application/javascript'))
    ctx.route('**/clipper.js', lambda r: r.fulfill(path=CLIP, content_type='application/javascript'))
    ctx.route('https://fonts.googleapis.com/**', lambda r: r.fulfill(body='', content_type='text/css'))
    ctx.route('https://fonts.gstatic.com/**', lambda r: r.abort())
    ctx.route('https://stitch.test/**', serve)
    pg.goto('https://stitch.test/index.html')
    try:
      if wait_plan: pg.wait_for_function('window.__ss && window.__ss.ENG.plan && !window.__ss.ENG.busy', timeout=90000)
      out=script(pg)
    except Exception as e:
      out='ERR '+str(e)[:400]
    b.close()
    return logs,out
