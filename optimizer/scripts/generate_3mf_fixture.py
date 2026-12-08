"""Regenerate the original cube fixture as a deterministic Core 3MF package."""
from pathlib import Path
import hashlib
import json
import zipfile

root = Path(__file__).resolve().parents[1] / 'tests/fixtures/synthetic'
vertices, triangles = [], []
for line in (root / 'cube_20mm.obj').read_text().splitlines():
    fields = line.split()
    if fields[:1] == ['v']:
        vertices.append('<vertex x="{}" y="{}" z="{}"/>'.format(*fields[1:]))
    elif fields[:1] == ['f']:
        triangles.append('<triangle v1="{}" v2="{}" v3="{}"/>'.format(*(int(i) - 1 for i in fields[1:])))
parts = {
    '[Content_Types].xml': '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>',
    '_rels/.rels': '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="model" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel" Target="/3D/3dmodel.model"/></Relationships>',
    '3D/3dmodel.model': '<model xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" unit="millimeter"><resources><object id="1" name="Synthetic cube"><mesh><vertices>' + ''.join(vertices) + '</vertices><triangles>' + ''.join(triangles) + '</triangles></mesh></object></resources><build><item objectid="1"/></build></model>',
}
path = root / 'cube_20mm.3mf'
with zipfile.ZipFile(path, 'w') as archive:
    for name, text in parts.items():
        entry = zipfile.ZipInfo(name, (2026, 11, 3, 0, 0, 0))
        entry.compress_type = zipfile.ZIP_STORED  # Stable bytes across zlib versions.
        entry.create_system = 3
        entry.external_attr = 0o100644 << 16
        archive.writestr(entry, text.encode())
manifest_path = root / 'manifest.json'
manifest = json.loads(manifest_path.read_text())
fixture = dict(manifest['fixtures'][0])
fixture.update(id='FX-CUBE-3MF', path=path.name, sha256=hashlib.sha256(path.read_bytes()).hexdigest(), source='Original synthetic cube from this repository, packaged by scripts/generate_3mf_fixture.py; no third-party model bytes')
manifest['fixtures'] = [f for f in manifest['fixtures'] if f['id'] != fixture['id']] + [fixture]
manifest_path.write_text(json.dumps(manifest, indent=2) + '\n')
