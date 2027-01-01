# Julibrot presenter device module

`device.rs:296–362` collects the GPU resources and presenter state used by the app.

Follow a scene from [submission](device/scene/README.md) to `device/poll.rs:11–90` or a warp through `device/warp.rs:278–478`.

The diagnostic copy path lives in `device/readback.rs:156–327`. Its bytes depend on which route the surface supports.

The single-owner and fixed-event-order requirements are documented in [`../../../../../../docs/julibrot/present.md`](../../../../../../docs/julibrot/present.md).
