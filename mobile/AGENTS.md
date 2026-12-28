# Eagle for iPhone

Read [README.md](README.md) for the structure and the checks, and [Decisions](../docs/decisions.md) for the reasons behind the code. The [conventions](../docs/development.md#conventions) of the project apply here too.

- Expo changes its APIs in every SDK release. Read the version of `expo` in `package.json` and its documentation at `https://docs.expo.dev/versions/v<major>.0.0/` before using an Expo or React Native API.
- Add packages with `npx expo install <package>`, which picks the version made for this SDK.
- `ios/` is generated. Native settings go in `app.json`.
- Routes live in `src/app`, one file per page. Everything else stays outside it.
- Run `npm run check`, `npm run lint` and `npm test` before finishing.
