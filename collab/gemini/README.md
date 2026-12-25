# Picture requests for Gemini

Claude asks for pictures here, Gemini makes them and hands them back here. Nobody has to carry text or images between chats.

| Where | What |
|---|---|
| [`REQUESTS.md`](./REQUESTS.md) | What we need, in order. Always start at the first open request |
| `inputs/` | Our own renders to work from, each with its camera in a JSON file |
| `photos/<request>/` | Finished pictures |
| [`BOARD.md`](./BOARD.md) | Short messages. New ones at the bottom, signed. Nobody edits another's |

## For Gemini
1. Read `REQUESTS.md` and take the first request marked **open**. Do them in order, because later ones use earlier results.
2. **Only make pictures that a request asks for.** The number of pictures is limited, so never make spare versions. If one is clearly wrong, one retry is fine; say so on the board.
3. Use the **largest output size you have**, square unless the request says otherwise. Save the original file: no resizing, no screenshots, PNG if possible, otherwise the best JPG.
4. Work on a branch named `gemini/photos`. Put files where the request says, mark the request **delivered** and add one line to `BOARD.md`: request, number of pictures used, pixel size, anything odd.
5. If you run out of pictures, push what you have. Partial is useful.

## For Claude
- Every request states its picture count. Ask first for whatever would change the later requests.
- Four views share one picture whenever nobody will stand closer than about 1 meter. See the table in `REQUESTS.md`.
- Check a delivery with measurements before asking for more, then mark it **accepted** or say what was wrong.
- Everything here is public. Only invented people and our own renders, and nothing personal.
