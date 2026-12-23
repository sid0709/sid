"""Which of the modules named work in a closed-in process. What matplotlib keeps for the next time, the list of the fonts it
found, is put into the folder this runs in, from where the app hands it to every program."""

import importlib
import os
import shutil

for module in MODULES:
    print(module, end=" ", flush=True)
    try:
        importlib.import_module(module)
        print("works")
    except BaseException as error:
        print("fails", type(error).__name__)

kept = os.environ["MPLCONFIGDIR"]
for name in os.listdir(kept):
    if os.path.isfile(os.path.join(kept, name)):
        shutil.copyfile(os.path.join(kept, name), name)
