"""Bytes packed into the RGB channels of a lossless PNG: every browser can decompress it natively."""
import json, numpy as np
from PIL import Image
def save(path, arrays, meta):
    blob, toc = b'', {}
    for k, a in arrays.items():
        a = np.ascontiguousarray(a); blob += b'\0'*(-len(blob) % 4)
        toc[k] = [a.dtype.name, len(blob), list(a.shape)]; blob += a.tobytes()
    n = (len(blob)+2)//3; w = min(2048, max(64, int(np.ceil(n**.5)))); h = -(-n//w)
    buf = np.zeros(w*h*3, np.uint8); buf[:len(blob)] = np.frombuffer(blob, np.uint8)
    Image.fromarray(buf.reshape(h, w, 3)).save(path+'.png', optimize=False, compress_level=9)
    json.dump({'toc': toc, **meta}, open(path+'.json', 'w'), separators=(',', ':'))
