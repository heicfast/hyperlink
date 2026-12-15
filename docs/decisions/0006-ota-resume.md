# ADR-0006: OTA restarts from chunk 0

No evidence the device supports resume-after-interruption (reference
app restarts transfers). Decision: restart from chunk 0 on failure;
resume support only if hardware tests (H-3) prove the device keeps
state. Safety gates are documented in spec PROTO-0006.
