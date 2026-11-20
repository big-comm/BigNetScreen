# Encoded test fixtures

`nvenc-idr-160x96.h264` is one Annex B access unit (AUD, SPS, PPS, IDR) from
`nvh264enc` at 160x96, constrained baseline, as BigNetScreen configures it.
Its SPS has a VUI without `bitstream_restriction` and three reference frames,
the case `pipeline::decode_buffer` rewrites. Regenerate it on an NVIDIA machine
with:

```sh
gst-launch-1.0 videotestsrc num-buffers=2 \
  ! video/x-raw,width=160,height=96,framerate=60/1 \
  ! nvh264enc preset=low-latency-hq rc-mode=cbr bitrate=500 gop-size=60 \
      bframes=0 zerolatency=true aud=true \
  ! video/x-h264,profile=constrained-baseline,stream-format=byte-stream,alignment=au \
  ! filesink location=out.h264
```

and keep the bytes before the second access unit delimiter.

`mpegtsmux-pat.ts` is one 188-byte PAT packet from `mpegtsmux` (GStreamer
1.28.9): an adaptation field of stuffing (length 166) in front of program 1,
whose PMT is on PID 0x20. Regenerate it with:

```sh
gst-launch-1.0 videotestsrc num-buffers=10 ! x264enc ! h264parse \
  ! mpegtsmux ! filesink location=out.ts
```

and keep the first packet on PID 0.
