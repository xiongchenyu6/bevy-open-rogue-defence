import hashlib
import re
import tempfile
import unittest
from pathlib import Path
from generate_web_manifest import GATES, MENU, TOKEN, generate, resource_group

GAME = Path(__file__).resolve().parents[1] / 'src/game'


class ManifestTests(unittest.TestCase):
    def test_reproducible_content_identity_and_download_variants(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            root = base / 'dist'
            root.mkdir()
            template = base / 'worker.js'
            template.write_text('const MANIFEST = ' + TOKEN + ';')
            inputs = {'index.html': b'<html>game</html>', 'game.js': b'game',
                      'game.wasm': b'raw', 'game.wasm.gz': b'gzip',
                      'assets/model.glb': b'model', 'build.json': b'receipt'}
            for name, data in inputs.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            first = generate(root, 'revision', template)
            second = generate(root, 'revision', template)
            self.assertEqual(first, second)
            entries = {f['path']: f for f in first['files']}
            self.assertEqual(set(entries), set(inputs) - {'build.json'})
            self.assertEqual(entries['game.wasm']['encoding'], 'raw')
            self.assertEqual(entries['game.wasm.gz']['encoding'], 'gzip')
            self.assertEqual(entries['assets/model.glb']['sha256'], hashlib.sha256(b'model').hexdigest())
            self.assertEqual(entries['assets/model.glb']['bytes'], 5)
            self.assertNotIn(TOKEN, (root / 'sw.js').read_text())
            (root / 'build.json').write_text('new receipt')
            self.assertEqual(first, generate(root, 'revision', template))
            (root / 'game.js').write_text('changed')
            self.assertNotEqual(first['version'], generate(root, 'revision', template)['version'])
            changed = generate(root, 'revision', template)
            metadata_only = generate(root, 'other-revision', template)
            self.assertEqual(changed['version'], metadata_only['version'])
            self.assertNotEqual(changed['revision'], metadata_only['revision'])

    def test_menu_shared_pack_and_every_gate_are_groups_of_their_own(self):
        for path in ('index.html', 'assets/fonts/text.ttf', 'assets/ui/kit.webp', 'assets/ui/places/dawn_pass.mips.webp', 'assets/data/campaign.json'):
            self.assertEqual(resource_group(path), 'core', path)
        for path in ('assets/figures/stone_warden.fig', 'assets/ui/portraits/stone_warden.webp', 'assets/audio/hits/flesh.ogg', 'assets/shaders/plate.wgsl'):
            self.assertEqual(resource_group(path), 'combat', path)
        self.assertEqual(resource_group('assets/places/dawn_pass/plate.mips.webp'), 'gate-1')
        self.assertEqual(resource_group('assets/places/rift_citadel/height.webp'), 'gate-6')
        self.assertEqual(resource_group('assets/audio/places/dawn_pass.ogg'), 'gate-1')
        self.assertEqual(resource_group('assets/audio/pages/tap.ogg'), 'core')
        self.assertEqual(resource_group('assets/audio/music/menu_1.ogg'), 'core')
        self.assertEqual(resource_group('assets/places/dawn_pass/place.json'), 'optional')

    def test_page_and_game_speak_of_the_same_files(self):
        campaign = (GAME / 'campaign.rs').read_text()
        self.assertEqual(tuple(re.findall(r'"([a-z_]+)"', campaign.split('PLACES: [')[1].split('= [')[1].split(']')[0])), GATES)
        listed = (GAME / 'demand_assets.rs').read_text().split('fn menu_asset')[1].split('[')[1].split(']')[0]
        self.assertEqual([name.removeprefix('assets/').rstrip('/') for name in MENU], re.findall(r'"([^"]+)"', listed))

    def test_missing_entrypoint_and_invalid_template_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            template = root / 'sw.js'
            template.write_text(TOKEN)
            with self.assertRaisesRegex(ValueError, 'index.html'):
                generate(root, 'test', template)
            (root / 'index.html').write_text('game')
            template.write_text('no placeholder')
            with self.assertRaisesRegex(ValueError, 'placeholder'):
                generate(root, 'test', template)


if __name__ == '__main__':
    unittest.main()
