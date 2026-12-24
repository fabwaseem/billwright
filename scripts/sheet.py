# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Contact sheet for reviewing screenshots: sheet.py out.png columns a.png b.png ..."""
import sys
from PIL import Image
out, cols, names = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
ims = [Image.open(n).convert("RGB") for n in names]
w, h = ims[0].size
o = Image.new("RGB", ((w + 8) * cols, (h + 8) * -(-len(ims) // cols)))
for i, x in enumerate(ims):
    o.paste(x, ((i % cols) * (w + 8), (i // cols) * (h + 8)))
o.save(out)
