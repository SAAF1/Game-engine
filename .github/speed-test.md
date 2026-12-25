This measures how fast your Mac draws our test scene. It takes about 5 minutes, up to 15 on a slow machine. The download is about 100 MB. The result holds the speed and the kind of chip, memory and screen. Nothing about you, and nothing is sent anywhere.

Close other programs and plug in the charger first.

## The quick way
Press Command and Space, type **Terminal** and press Enter. Copy this whole line, paste it there and press Enter:

```
( folder=$(mktemp -d) && cd "$folder" && curl -fL -o game-engine-macos.tar.gz "https://github.com/SAAF1/Game-engine/releases/download/speed-test/game-engine-macos.tar.gz" && echo "SHA256  game-engine-macos.tar.gz" | shasum -a 256 -c - && tar -xzf game-engine-macos.tar.gz && ./game-engine-macos/benchmark.command < /dev/null && pbcopy < game-engine-macos/benchmark.txt && echo "Copied. Paste it into the chat" || echo "It didn't work. Copy this window's text into the chat" )
```

It fetches our program from this page and starts it. A program fetched this way skips the Mac's check for unknown developers, so only do this if you trust us. The other way is below.

Three windows with ships open, one after the other. Leave them alone. After that the Mac works for 30 seconds without a window. When Terminal says **Copied**, paste into the chat.

## The way with clicks
1. Download **game-engine-macos.tar.gz** below and double-click it in your Downloads folder. A folder appears. If a folder is already there, just open it. Ignore the two "Source code" files.
2. Open the folder and double-click **benchmark**.
3. The Mac says that Apple could not verify it, because it isn't signed. Press **Done**, not Move to Trash.
4. Open **System Settings > Privacy & Security**, scroll down, press **Open Anyway** and confirm with your password or Touch ID. If nothing opens then, double-click **benchmark** again.
5. If the Mac now says the same about **eng-view**, do steps 3 and 4 for that one too. Then press **Enter** in the text window. If the text window says it didn't work while the Mac is still asking, ignore that and go on.
6. If it asks whether Terminal may use your Downloads folder, press **Allow**.
7. Three windows with ships open, one after the other. Leave them alone. After that the Mac works for 30 seconds without a window. Then a small text opens: **paste all of it into the chat.**

## What we couldn't check
- We haven't seen the Mac's warnings ourselves. Their words, and how often they appear, may differ a little.
- It ran on GitHub's test Mac. Nobody has run this second version on a real one yet.

If it doesn't work, copy the text in its window into the chat.
