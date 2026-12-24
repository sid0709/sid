"""What a judge reads of the files a run left."""

import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import deliverables  # noqa: E402

S = 'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"'
W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'


class Deliverables(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)

    def archive(self, name: str, parts: dict) -> Path:
        with zipfile.ZipFile(self.root / name, "w") as made:
            for part, words in parts.items():
                made.writestr(part, words)
        return self.root / name

    def test_a_workbook_is_read_sheet_by_sheet_with_its_formulas(self):
        book = self.archive("a.xlsx", {
            "xl/workbook.xml": f'<workbook {S}><sheets><sheet name="Prices"/><sheet name="Notes"/></sheets></workbook>',
            "xl/sharedStrings.xml": f"<sst {S}><si><t>Kettle</t></si><si><r><t>Red </t></r><r><t>pot</t></r></si></sst>",
            "xl/worksheets/sheet1.xml": f'<worksheet {S}><sheetData><row><c t="s"><v>0</v></c><c><v>20</v></c></row><row><c t="s"><v>1</v></c><c><f>B1*2</f><v>40</v></c></row></sheetData></worksheet>',
            "xl/worksheets/sheet2.xml": f'<worksheet {S}><sheetData><row><c t="inlineStr"><is><t>checked</t></is></c></row></sheetData></worksheet>'})
        self.assertEqual(deliverables.read(book), "[sheet Prices]\nKettle\t20\nRed pot\t40 (=B1*2)\n[sheet Notes]\nchecked")

    def test_a_document_and_a_picture_and_a_broken_file(self):
        self.assertEqual(deliverables.read(self.archive("a.docx", {"word/document.xml": f"<w:document {W}><w:body><w:p><w:r><w:t>One </w:t></w:r><w:r><w:t>line</w:t></w:r></w:p><w:p><w:r><w:t>Two</w:t></w:r></w:p></w:body></w:document>"})), "One line\nTwo")
        (self.root / "page.png").write_bytes(b"x")
        self.assertIsNone(deliverables.read(self.root / "page.png"))
        (self.root / "bad.xlsx").write_bytes(b"no archive")
        self.assertIn("could not be read", deliverables.read(self.root / "bad.xlsx"))

    def test_long_files_are_cut_in_the_middle_and_none_is_none(self):
        self.assertIsNone(deliverables.text(None))
        self.assertIsNone(deliverables.keep(self.root / "nowhere", self.root / "to"))
        (self.root / "f").mkdir()
        for name in ("a.txt", "b.txt", "c.txt", "d.txt", "e.txt"):
            (self.root / "f" / name).write_text("s" + "x" * 90_000 + "e", encoding="utf-8")
        said = deliverables.text(self.root / "f")
        self.assertLess(len(said), deliverables.MOST_OF_ALL + 1_000)
        self.assertTrue("characters left out" in said and "=== e.txt (90002 bytes)" in said, "each file is named")


if __name__ == "__main__":
    unittest.main()
