# Update test fixtures

- `Test.app.tar.gz`: a fake bundle holding `Test.app/Contents/Info.txt` ("test app 0.2.0").
- `Test.app.tar.gz.sig`: its signature from `tauri signer sign` with a throwaway key. The key's public half is `test.key.pub`, and its private half was deleted.
- `other.sig`: the same archive signed with a second throwaway key, so it must not verify against `test.key.pub`.
