@AGENTS.md

# Claude 専用(android)
- ビルドが長いので、作業中は `cd android && ./gradlew -q :shared:testAndroidHostTest :androidApp:testDebugUnitTest` だけ回し、終える前に `make check`
- `local.properties` は読まない・書かない(settings.json で deny)。SDK の場所は `make setup` が書く
