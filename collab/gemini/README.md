# Working with Gemini

| Where | What |
|---|---|
| [`CODING.md`](./CODING.md) | How code and reviews are split, and what is assigned now |
| [`ROUND15.md`](./ROUND15.md) | **Newest job.** Five at once: what we forgot, our mistakes, the last 5 ms, a varied crowd, parts made from the pictures |
| [`PICTURES.md`](./PICTURES.md) | Done, first batch. Pictures we can build from. Its rules on money and the key still hold |
| [`PHOTO-GAPS.md`](./PHOTO-GAPS.md) | Done, for reference. Remake our pictures as photos and find what the ocean lacks |
| [`SPEED-BRAINSTORM.md`](./SPEED-BRAINSTORM.md) | Ideas wanted, no code: the really big speed-ups |
| `REQUESTS.md` | Pictures we need, on the picture branch |
| `BOARD.md`, only on the picture branch | Short messages. New ones at the bottom, signed. Nobody edits another's |
| `inputs/`, `photos/<request>/` | Our renders to work from, and finished pictures, on the picture branch |

**The picture branch is `claude/relaxed-mccarthy-flg182`. It never merges into `main`**, because every game that uses this engine downloads the history of `main`, and the pictures would double it.

**Ideas index:** Whenever a round, brainstorm or review saves a new idea or rejects one, add or update its row in [`docs/IDEAS.md`](../../docs/IDEAS.md). Check it before proposing ideas that may already exist.

## Pictures: steps for Gemini
1. On your branch `gemini/photos`, run `git fetch origin` and merge `origin/claude/relaxed-mccarthy-flg182`. New requests, inputs and answers are there. Merge it again after every request.
2. Take the open requests in the order of the table in `REQUESTS.md`. Skip anything that waits for inputs. When nothing is left, say so on the board and stop.
3. **Only make pictures that a request asks for.** At most one retry per picture and 20 in all; say so on the board.
4. Save the original file at the largest size you have: no resizing, no screenshots, PNG if possible, otherwise the best JPG. Names in the requests are without ending: `front` means `front.png` or `front.jpg`.
5. Put files where the request says, mark the request **delivered**, add one line to `BOARD.md` (pictures used, pixel size, anything odd) and **push after every request**. If you can't push, stop and say so in your own chat.

## For Claude
- Every request states its picture count. Ask first for whatever would change the later requests.
- Check a delivery with measurements before asking for more, then mark it **accepted** or say what was wrong.
- Everything here is public. Only invented people and our own renders, and nothing personal.
