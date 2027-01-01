# Expected answers for "when something lets go"
Written before the code. `python3 expected.py` (numpy, under a minute) makes both lists from springs and masses, with no closed formula for the answers. With a mesh two and four times finer, give, stored work, end speed and swings move by less than 2%. The end speed is for the first moments only; later a bent end slows by up to 10%. Not in it: own weight, shearing, air, large bends, and the work of tearing. So 25% is fair, and the numbers of the materials are round guesses.
What a scene must show in the running simulation:
1. A rope cut while slack stores 0 and its ends get no speed.
2. A jerk of four times the strength stores and throws exactly as much as a load of one time the strength.
3. At a break, the energy of all that flies is never above stored + blow - tearing, and never below 0.
4. A big piece that comes free gets no extra speed in the step of the break.
5. Each break, and a rope cut by an order, writes one fact with place, direction, load, material and stored work; the place of a cut is where the order said.
6. A plain `Vanish` writes no fact.
7. A joint without a strength stores 0.
8. Both ends of a broken rope are on the list of remains; the 201st remain pushes out the oldest, and only that one.
9. Saving and loading in the middle, with remains on the list and a swing under way, changes nothing afterwards.
10. A thing that loses its load without breaking swings through its unloaded place and ends there; above about 15 swings a second it goes there without swinging. The simulation's own places stay the same with or without it.
