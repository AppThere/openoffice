/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"



#include <stdlib.h>

#include <stdio.h>
#include "hintids.hxx"
#include <tools/resid.hxx>
#include <svl/macitem.hxx>
#include <svl/zforlist.hxx>
#include <svl/zformat.hxx>
#include <svl/urihelper.hxx>
#include <sfx2/linkmgr.hxx>

#ifndef _SVSTDARR_USHORTS_DECL
#define _SVSTDARR_USHORTS
#include <svl/svstdarr.hxx>
#endif
#include <editeng/lrspitem.hxx>
#include <editeng/tstpitem.hxx>
#include <fmtinfmt.hxx>
#include <fmtfld.hxx>
#include <frmatr.hxx>
#include "doc.hxx"
#include "docary.hxx"
#include "fldbas.hxx"
#include "flddat.hxx"
#include "docufld.hxx"
#include "chpfld.hxx"
#include "ddefld.hxx"
#include "expfld.hxx"
#include "reffld.hxx"
#include "usrfld.hxx"
#include "dbfld.hxx"
#include "txtfld.hxx"
#include "ndtxt.hxx"

//really used ids from old sw3ids.hxx
#define SWG_INETBROWSER 0x000e      // URL-Grf-Nodes, Browse-Flag, Format-Ums.
#define SWG_NEWFIELDS   0x0200      // Felder mit Numberformatter-Zahlenformat
#define SWG_EXPORT40    0x0110      // Version fuer 4.0-Export ab 5.0

using namespace nsSwDocInfoSubType;


//#include "poolfmt.hxx"        // fuer InSetExpField
//#include "poolfmt.hrc"        // fuer InSetExpField

//#if !defined(UNX) && !defined(MSC) && !defined(PPC) && !defined(CSET) && !defined(__MWERKS__) && !defined(WTC)

//#define FIELDFNTAB_SIZE 37
//#if FIELDFNTAB_SIZE != RES_FIELDS_END - RES_FIELDS_BEGIN
//#error Feld-Tabelle ist ungueltigt. Wurden neue Hint-IDs zugefuegt ??
//#endif

//#endif

//#define SWG_AUTHORITY_ENTRY_LCL   'E'

//sal_Char __FAR_DATA sSW3IO_FixedField[] = "FixedExport";
//sal_Char __FAR_DATA sSW3IO_AuthorityField[] = "AuthorityExport";
/* #108791# */
//sal_Char __FAR_DATA sSW3IO_DropDownField[] = "DropDownExport";


static OldFormats aOldTimeFmt[] =
{
	// Zeitfelder:
	{ NF_TIME_HHMMSS,					TF_SYSTEM },		// Systemzeit
	{ NF_TIME_HHMM,					TF_SSMM_24 },		// 23:25
	{ NF_TIME_HHMMAMPM,				TF_SSMM_12 },		// 11:25 PM

	{ NF_NUMERIC_START,				0 }				// Tabellenende
};

static OldFormats aOldGetSetExpFmt40[] =
{
	{ NF_TEXT,						VVF_CMD },		// Kommando anzeigen
	{ NF_TEXT,						VVF_INVISIBLE },	// unsichtbar
	{ NF_PERCENT_INT,					VVF_XXP },		// 1234%
	{ NF_PERCENT_DEC2,				VVF_XX_XXP },   	// 1.234,56%
	{ NF_TEXT,						VVF_CLEAR },		// ???

	{ NF_NUMBER_SYSTEM,				VVF_SYS }, 		// Zahlenformat aus der
													// Systemeinstellung
	{ NF_NUMBER_INT,					VVF_X },			// 1234
	{ NF_NUMBER_DEC2,					VVF_X_X },   		// 1234,5
	{ NF_NUMBER_DEC2,					VVF_X_XX },   	// 1245,56
	{ NF_NUMBER_1000DEC2,				VVF_XX_XX },   	// 1.234,56
	{ NF_NUMBER_1000DEC2,				VVF_XX_X },   	// 1.234,5
	{ NF_NUMBER_1000DEC2,				VVF_XX_XXX },		// 1.234,567
	{ NF_CURRENCY_1000DEC2,			VVF_SYS_CUR },	// W?hrungsformat aus der
													// Systemeinstellung
													// (1.234,00 DM)
	{ NF_CURRENCY_1000INT,			VVF_X_CUR },		// 1234 DM
	{ NF_CURRENCY_1000DEC2,			VVF_XX_XX_CUR },  // 1234,56 DM 1234,00 DM
	{ NF_CURRENCY_1000DEC2_DASHED,	VVF_XX_X0_CUR },  // 1234,56 DM 1234,-- DM
	{ NF_CURRENCY_1000INT,			VVF_CUR_X },   	// DM 1234
	{ NF_CURRENCY_1000DEC2,			VVF_CUR_XX_XX },  // DM 1234,56 DM 1234,00
	{ NF_CURRENCY_1000DEC2_DASHED,	VVF_CUR_XX_X0 },  // DM 1234,56 DM 1234,--

	{ NF_NUMERIC_START, 				0  }				// Tabellenende
};

static OldFormats aOldGetSetExpFmt30[] =
{
	{ NF_TEXT,						VVF_CMD },		// Kommando anzeigen
	{ NF_TEXT,						VVF_INVISIBLE },	// unsichtbar
	{ NF_PERCENT_INT,					VVF_XXP },		// 1234%
	{ NF_PERCENT_DEC2,				VVF_XX_XXP },   	// 1.234,56%
	{ NF_TEXT,						VVF_CLEAR },		// ???

	{ NF_NUMBER_SYSTEM,				0x0020 }, 		// Zahlenformat aus der
													// Systemeinstellung
	{ NF_NUMBER_INT,					0x0080 },			// 1234
	{ NF_NUMBER_1000DEC2,				0x0100 },   		// 1.234,56
	{ NF_NUMBER_DEC2,					0x0100 },   		// 1234,5
	{ NF_NUMBER_DEC2,					0x0100 },  		// 1245,56
	{ NF_NUMBER_1000DEC2,				0x0100 },   		// 1.234,5
	{ NF_NUMBER_1000DEC2,				0x0100 },			// 1.234,567
	{ NF_CURRENCY_1000DEC2,			0x0200 },			// W?hrungsformat aus der
													// Systemeinstellung
													// (1.234,00 DM)
	{ NF_CURRENCY_1000INT,			0x1000 },			// 1234 DM
	{ NF_CURRENCY_1000DEC2,			0x1000 },  		// 1234,56 DM 1234,00 DM
	{ NF_CURRENCY_1000DEC2_DASHED,	0x1000 },  		// 1234,56 DM 1234,-- DM
	{ NF_CURRENCY_1000INT,			0x1000 },   		// DM 1234
	{ NF_CURRENCY_1000DEC2,			0x1000 },  		// DM 1234,56 DM 1234,00
	{ NF_CURRENCY_1000DEC2_DASHED,	0x1000 }, 		// DM 1234,56 DM 1234,--

	{ NF_NUMERIC_START, 				0  }				// Tabellenende
};

