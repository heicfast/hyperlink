# Dependency exceptions

- **typescript 6.0.3** (npm `latest` is 7.0.2): the TypeScript 7 line is
  the native port; typescript-eslint 8.76 does not support it yet
  (typescript-eslint#10940). TS 6 is Microsoft's actively maintained
  JS-API line for this purpose. Exit plan: move back to `latest` when
  typescript-eslint ships TS 7 support.

No pre-releases, no other pins, no git dependencies.
