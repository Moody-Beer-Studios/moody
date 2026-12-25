# Teaching Moody its voice commands

What `crates/moody-analysis/src/voice/weights.i8` was made with. Not needed to build Moody: only
to teach the network again, for another word or a better ear. How good the present one is stands in
`docs/design/details/voice.md`; whose sound it learned from, in the `NOTICE` beside the weights.

It needs Python with `numpy scipy soundfile torch` and, for the computer voices,
`sherpa-onnx==1.12.40` (later ones lack the Piper voices' pronunciation). About 16 GB of memory,
10 GB of disk and two and a half hours on 4 cores. Work in an empty folder outside the repository:

| Folder | What goes in it |
|---|---|
| `mswc/`, `splits/` | [Multilingual Spoken Words Corpus](https://mlcommons.org/datasets/multilingual-spoken-words/), English: the clips through `gather.py`, and its lists of splits |
| `commands/` | [Speech Commands v0.02](https://storage.googleapis.com/download.tensorflow.org/data/speech_commands_v0.02.tar.gz) |
| `guitar/` | the microphone recordings of [GuitarSet](https://zenodo.org/records/3371780), as `.wav` |
| `tts/` | Piper's voices of `say.py`, from [sherpa-onnx's releases](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) |

Then, with `T` the path of this folder:

```sh
curl -L <the English clips' .tar.gz> | python $T/gather.py
for k in 0 1 2; do python $T/say.py $k 5200 & done; wait
for k in 0 1 2 3; do python $T/prepare.py $k & done; wait
python $T/teach.py 9000 first.pt
python $T/teach.py 14000 net.pt first.pt
python $T/measure.py net.pt
python $T/export.py net.pt weights.i8
```

The words are in `sound.py`, in the order `voice/net.rs` has them; `measure.py` decides as `voice.rs`
does, with the same constants. A word added to one is added to the other, and to `voice/words.rs`.
The present weights were taught with phrases of an earlier `say.py`, with the same voices in other
shares.
