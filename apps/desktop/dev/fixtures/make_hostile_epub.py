"""Builds an EPUB that tries to run code and to reach the internet, for the
test that checks the reader never lets it. Nothing in it is harmful: it only
sets a mark that the test looks for."""
import sys, zipfile

MARK = "top.__hostile = '{how}'; parent.__hostile = '{how}'"
TRAPS = "".join([
    f"<script>{MARK.format(how='inline script')}</script>",
    '<script src="trap.js"></script>',
    f'<img src="missing.png" onerror="{MARK.format(how="onerror")}" alt=""/>',
    f'<svg xmlns="http://www.w3.org/2000/svg" onload="{MARK.format(how="svg onload")}" width="1" height="1"/>',
    f'<iframe src="javascript:{MARK.format(how="javascript iframe")}"></iframe>',
    '<img src="https://tracker.example/pixel.png" alt=""/>',
    '<link rel="stylesheet" href="https://tracker.example/style.css"/>',
    f'<p><a id="trap" href="javascript:{MARK.format(how="javascript link")}">A link</a></p>',
])
PARA = "<p>A quiet book with a few traps inside, to show that none of them work.</p>" * 30

out = sys.argv[1]
with zipfile.ZipFile(out, "w") as z:
    z.writestr(zipfile.ZipInfo("mimetype"), "application/epub+zip", compress_type=zipfile.ZIP_STORED)
    z.writestr("META-INF/container.xml", '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')
    z.writestr("OEBPS/content.opf", """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid">
 <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:identifier id="uid">urn:uuid:7d1e2f30-4a5b-4c6d-8e9f-a0b1c2d3e4f5</dc:identifier>
  <dc:title>A Book With Traps</dc:title><dc:creator>Biblion Tests</dc:creator><dc:language>en</dc:language>
  <meta property="dcterms:modified">2026-12-22T00:00:00Z</meta>
 </metadata>
 <manifest>
  <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  <item id="c1" href="c1.xhtml" media-type="application/xhtml+xml" properties="scripted svg"/>
  <item id="js" href="trap.js" media-type="application/javascript"/>
 </manifest>
 <spine><itemref idref="c1"/></spine>
</package>""")
    z.writestr("OEBPS/nav.xhtml", """<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head>
<body><nav epub:type="toc"><ol><li><a href="c1.xhtml">Traps</a></li></ol></nav></body></html>""")
    z.writestr("OEBPS/trap.js", MARK.format(how="script file") + ";")
    z.writestr("OEBPS/c1.xhtml", f"""<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="en"><head><title>Traps</title></head>
<body><h1>Traps</h1>{TRAPS}{PARA}</body></html>""")
