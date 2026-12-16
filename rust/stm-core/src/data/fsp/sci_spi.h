typedef struct st_sci_spi_div_setting { uint8_t brr; uint8_t cks; uint8_t mddr; } sci_spi_div_setting_t;
typedef struct st_sci_spi_extended_cfg { sci_spi_div_setting_t clk_div; } sci_spi_extended_cfg_t;
typedef struct st_sci_spi_instance_ctrl { uint32_t open; } sci_spi_instance_ctrl_t;