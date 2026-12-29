"""Sky map: NASA/GSFC SVS Deep Star Maps 2020 (Hipparcos-2, Tycho-2, Gaia DR2). Earth: NASA Blue Marble NG, Black Marble 2016."""
import sys, numpy as np
from PIL import Image; Image.MAX_IMAGE_PIXELS = None
raw, out, what = sys.argv[1:4]
if what == 'sky':
    import OpenEXR
    ch = OpenEXR.File(raw+'/star.exr').channels()
    c = ch['RGB'].pixels if 'RGB' in ch else np.stack([ch[k].pixels for k in 'RGB'], -1)
    c = np.nan_to_num(np.asarray(c, np.float32)); print('sky', c.shape, np.percentile(c, [50, 90, 99, 99.9, 100]))
    # stored as sqrt(x/4): decoded in the shader as 4*v*v, so bright stars keep headroom
    Image.fromarray((np.sqrt(np.clip(c, 0, 4)/4)*255+.5).astype(np.uint8)).save(out+'/sky.jpg', quality=90, subsampling=0)
elif what == 'clouds':  # NASA Blue Marble: Clouds, cloud_combined_2048.jpg
    Image.open(raw+'/cloud_combined_2048.jpg').convert('L').save(out+'/clouds.jpg', quality=88)
else:
    Image.open(raw+'/earth2.jpg').convert('RGB').resize((4096, 2048), Image.LANCZOS).save(out+'/earth.jpg', quality=86)
    Image.open(raw+'/night.jpg').convert('L').resize((4096, 2048), Image.BOX).save(out+'/night.jpg', quality=80)
