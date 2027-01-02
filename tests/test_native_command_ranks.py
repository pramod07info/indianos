import importlib.util
import unittest
from pathlib import Path

spec=importlib.util.spec_from_file_location("rank_contract",Path(__file__).resolve().parents[1]/"tools/verify_native_command_ranks.py")
mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod)

def record(query="CONSOLE",count=1,rows=None):
    if rows is None:
        rows=["ROW|1|OPEN TERMINAL|APP|CONSOLE|ALIAS MATCH","ROW|NONE","ROW|NONE","ROW|NONE"]
    return ("\n".join([f"Q|{query}|0|0|0|1|0|{count}","NEXT|NONE","NEXT|NONE","NEXT|NONE","RELAX|NONE",
                        f"PAGE|{count} RESULTS  1/1 ",*rows,"END"])+"\n").encode()

class NativeCommandRankContract(unittest.TestCase):
    def test_equal_complete_record(self):
        value=record()
        self.assertEqual(mod.compare(value,value,1)["states"],1)
        with self.assertRaisesRegex(ValueError,"coverage"):mod.compare(value,value,2)
        other=record(query="TERMINAL")
        with self.assertRaisesRegex(ValueError,"differ"):mod.compare(value,other,1)

    def test_rejects_missing_rows_duplicate_states_and_phantom_routes(self):
        good=record()
        duplicate=["ROW|1|OPEN TERMINAL|APP|CONSOLE|ALIAS MATCH"]*2+["ROW|NONE"]*2
        for bad in (b"",good[:-1],good+good,good.replace(b"NEXT|NONE\n",b"",1),
                    good.replace(b"ROW|NONE",b"ROW|2|FILES|APP|FOLDER|TITLE MATCH",1),
                    good.replace(b"PAGE|1 RESULTS",b"PAGE|2 RESULTS"),record(count=2,rows=duplicate),
                    good.replace(b"|1|0|1\n",b"|1|1|1\n")):
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):mod.parse(bad)
