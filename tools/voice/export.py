"""The taught numbers as crates/moody-analysis/src/voice/net.rs reads them: python export.py
NET.pt weights.i8. For every output of every layer a scale and an offset (f32), then its weights
in 127ths of the scale (i8)."""

import struct
import sys

import numpy as np
import torch

from teach import Net

net, out = Net(), bytearray()
net.load_state_dict(torch.load(sys.argv[1]))


def write(layer, norm=None, by_frame=False):
    weights = layer.weight.detach().clone()
    offsets = torch.zeros(len(weights)) if layer.bias is None else layer.bias.detach().clone()
    if norm is not None:
        gain = (norm.weight / (norm.running_var + norm.eps).sqrt()).detach()
        offsets = (offsets - norm.running_mean) * gain + norm.bias.detach()
        weights = weights * gain[:, None, None]
    if by_frame:
        weights = weights.permute(0, 2, 1)
    for row, offset in zip(weights.reshape(len(weights), -1).numpy(), offsets.numpy()):
        scale = float(np.abs(row).max()) or 1.0
        out.extend(struct.pack("<ff", scale, float(offset)) + np.round(row / scale * 127).astype("int8").tobytes())


write(net.i, net.n, True)
write(net.j, net.m, True)
for block in net.b:
    write(block.d, block.a)
    write(block.p, block.b)
write(net.o)
open(sys.argv[2], "wb").write(out)
print(len(out), "bytes")
