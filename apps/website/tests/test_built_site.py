"""Run after npm run build with python tests/test_built_site.py."""
import unittest
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urljoin, urlsplit

DIST = Path(__file__).resolve().parents[1] / "dist"
ORIGIN = "https://saivarshithm.dev"
BASE = "/noctyl-touch/"


class Page(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.targets = []
        self.ids = set()
        self.feed(path.read_text(encoding="utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if attrs.get("id"):
            self.ids.add(attrs["id"])
        for name in ("href", "src"):
            if attrs.get(name):
                self.targets.append(attrs[name])


class BuiltSiteTests(unittest.TestCase):
    def check_page(self, route):
        page = Page(DIST / route.strip("/") / "index.html")
        self.assertTrue(page.targets, f"No navigation or assets found for {route}")
        for target in page.targets:
            url = urlsplit(urljoin(ORIGIN + BASE + route.lstrip("/"), target))
            if url.netloc != urlsplit(ORIGIN).netloc:
                continue
            with self.subTest(route=route, target=target):
                self.assertTrue(url.path.startswith(BASE), url.path)
                path = DIST / unquote(url.path.removeprefix(BASE))
                if path.is_dir():
                    path = path / "index.html"
                self.assertTrue(path.is_file(), f"Missing {path}")
                if url.fragment and path.suffix == ".html":
                    self.assertIn(unquote(url.fragment), Page(path).ids)

    def test_home_links_assets_and_anchors(self):
        self.check_page("/")

    def test_docs_links_assets_and_anchors(self):
        self.check_page("/docs/")

    def test_download_links_assets_and_anchors(self):
        self.check_page("/download/")


if __name__ == "__main__":
    unittest.main()
