import unittest

if __package__:
    from . import startup_curve as curve
else:
    import startup_curve as curve


class StartupCurve(unittest.TestCase):
    def test_only_exact_publish_and_loop(self):
        c = curve
        stock = {c.START: c.STOCK, c.NEXT: c.LOOP}
        stage = {c.START: c.JUMP, c.THUNK: c.CODE, c.NEXT: c.LOOP}
        sections = {c.START: b".elf0", c.NEXT: b".elf0", c.THUNK: b".svtext", c.PUBLISH: b".svboot"}

        def verify(pin=c.STAGE):
            return c.reviewed_sites(c.BASE, pin, lambda a, n: stock[a][:n],
                                    lambda a, n: stage[a][:n], sections.get)

        self.assertEqual(verify(), {0x0408F836})
        self.assertFalse(verify("changed"))
        for blocks in (stock, stage):
            for addr, data in blocks.items():
                for i, byte in enumerate(data):
                    blocks[addr] = data[:i] + bytes([byte ^ 1]) + data[i+1:]
                    self.assertFalse(verify(), (addr, i))
                blocks[addr] = data
        sections[c.PUBLISH] = b".svtext"
        self.assertFalse(verify())
