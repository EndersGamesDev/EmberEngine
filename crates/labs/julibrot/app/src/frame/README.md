# Julibrot frame scheduling

The app uses the platform-neutral schedule and the browser frame loop here to turn control edits into visible pictures.

`schedule.rs:507–650,854–941` controls manual updates, accepted-warp draft skips and ticket matching. The promotion design at `schedule.rs:54–252` is disabled.

`loop.rs:574–581,2734–3068` orders capture, completion, view writes, reference service, scene selection and warp submission.

The required refresh ordering and bounded-work argument live in [`../../../../../../docs/julibrot/app.md`](../../../../../../docs/julibrot/app.md), with presentation event semantics in [`../../../../../../docs/julibrot/present.md`](../../../../../../docs/julibrot/present.md).
