# Yuancon navigation and desktop configuration

Use the five measured buttons on Yuancon 1CCF:101C: 1 left, 4 right, 2 down, 3 up, 9 confirm. Up/down select previous/next like left/right. Do not interpret its analog knobs or button 10 as launcher navigation. Preserve generic gamepads and existing native controllers.

1. Add a pure profile with regression tests for all five buttons, unrelated devices and knobs/submonitor isolation.
2. Route the browser gamepad polling through the profile before standard mapping.
3. Read desktop configuration through an unpackaged process; back it up and ensure the four requested games and NABLA's prepared launcher are present.
4. Build the standalone executable, verify tests, update the scheduled-task executable, and reopen the launcher in the desktop context.
