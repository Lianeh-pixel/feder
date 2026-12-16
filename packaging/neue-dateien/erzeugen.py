# Erzeugt die leeren Vorlagen für Explorer „Neu“ (Windows-Setup, ShellNew):
# leer.docx (A4, Carlito 11), leer.xlsx (Blatt „Tabelle1“), leer.pptx (16:9).
# Braucht: pip install python-docx openpyxl python-pptx
#   python3 packaging/neue-dateien/erzeugen.py
import os
from docx import Document
from docx.shared import Cm, Pt
from openpyxl import Workbook
from pptx import Presentation
from pptx.util import Emu

D = os.path.dirname(os.path.abspath(__file__))

doc = Document()
for s in doc.sections:
    s.page_width, s.page_height = Cm(21), Cm(29.7)
    s.left_margin = s.right_margin = Cm(2.5)
    s.top_margin = s.bottom_margin = Cm(2.5)
normal = doc.styles['Normal']
normal.font.name = 'Carlito'
normal.font.size = Pt(11)
doc.core_properties.author = ''
doc.core_properties.last_modified_by = ''
doc.core_properties.title = ''
doc.save(os.path.join(D, 'leer.docx'))

wb = Workbook()
wb.active.title = 'Tabelle1'
wb.properties.creator = ''
wb.save(os.path.join(D, 'leer.xlsx'))

prs = Presentation()
prs.slide_width, prs.slide_height = Emu(12192000), Emu(6858000)  # 16:9
prs.slides.add_slide(prs.slide_layouts[0])
prs.core_properties.author = ''
prs.core_properties.last_modified_by = ''
prs.save(os.path.join(D, 'leer.pptx'))
print('ok')
