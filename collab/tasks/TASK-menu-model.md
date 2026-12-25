# TASK: Menus without pictures

- **Status:** OPEN
- **Owner:** `@gemini`, branch `gemini/menu-model`, new crate `incoming/eng-menu/`, its own workspace
- **Reviewer:** the Sim lane
- **Milestone / gate:** 3, G7 and gate 8
- **Crates touched:** none. Only the thinking part, no Bevy: drawing comes after Milestone 2

## Goal
Pages, buttons, sliders, choices and key mapping as data and rules, so that every page works with keyboard or gamepad alone.

## Known facts
- Pages are text files (`ron`), checked when they load. No game words in the crate.
- Input comes as the commands of your `eng-input` (#78): up, down, left, right, accept, back, next and previous page.
- Settings are typed values with limits, saved as text, and unknown or damaged values fall back with a message.

## Done when
- [ ] A test walks every page of an example (main menu, pause, graphics, sound, controls, save and load) and reaches everything with four directions, accept and back. No dead end
- [ ] Changing a key: conflicts are shown, nothing can be left without a key that is needed to leave the page, and one button restores the defaults
- [ ] Layout in numbers for 1280 × 800 and 3840 × 2160 and text from 100% to 200%: nothing overlaps or leaves the screen, given measured text widths
- [ ] Text is looked up by name, so that a second language is only a file. Missing words are listed by a test
- [ ] Damaged files never crash: 10,000 random changes to the example
